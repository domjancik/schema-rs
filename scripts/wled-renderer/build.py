"""Build the separately licensed WLED renderer from its pinned source checkout."""
from argparse import ArgumentParser
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

SOURCE_COMMIT = "78361b97664e5a308eb3278fd8296f83f4fe30be"
COMPONENT = "components/wled_fx"


def git(source, *args):
    return subprocess.check_output(["git", "-C", str(source), "-c", "core.autocrlf=true", "-c", "core.filemode=false", *args], text=True).strip()


def build(source, clang, output):
    if git(source, "rev-parse", "HEAD") != SOURCE_COMMIT:
        raise SystemExit(f"Expected the renderer checkout at {SOURCE_COMMIT}")
    if git(source, "status", "--porcelain", "--untracked-files=no", "--", COMPONENT, "LICENSE"):
        raise SystemExit("Tracked renderer inputs must match the pinned revision")

    tracked = git(source, "ls-files", f"{COMPONENT}/wf_*.cpp").splitlines()
    sources = [source / path for path in tracked]
    groups = []
    for path in sources:
        if path.name.startswith("wf_effects_"):
            groups.extend(re.findall(r"(?m)^#define[ \t]+WLED_FX_GROUP_(\w+)\b",
                                     path.read_text(encoding="utf-8")))
    if not groups or len(groups) != len(set(groups)):
        raise SystemExit("Invalid renderer group declarations")

    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="schema-wled-") as temp:
        generated = Path(temp) / "groups.cpp"
        declarations = "\n".join(f"extern const EffectGroup EFFECT_GROUP_{group};" for group in groups)
        references = ", ".join(f"&EFFECT_GROUP_{group}" for group in groups)
        generated.write_text(
            '#include "wf_registry.h"\n'
            'namespace esphome { namespace wled_fx {\n'
            f'{declarations}\n'
            f'const EffectGroup *const LINKED_EFFECT_GROUPS[] = {{{references}}};\n'
            f'const unsigned LINKED_EFFECT_GROUP_COUNT = {len(groups)};\n'
            '} }\n',
            encoding="utf-8",
        )
        renderer = Path(temp) / "renderer.wasm"
        subprocess.run(
            [str(clang), "-std=c++17", "-O2", "-mexec-model=reactor", "-fno-exceptions",
             "-fno-rtti", "-Wl,--max-memory=1048576", "-DWLED_FX_HOST_BUILD", "-DWLED_FX_ALL_EFFECTS",
             "-I", str(source / COMPONENT), str(Path(__file__).with_name("adapter.cpp")),
             str(generated), *map(str, sources), "-o", str(renderer)],
            check=True,
        )
        shutil.copyfile(renderer, output)
        shutil.copyfile(source / "LICENSE", output.with_suffix(".LICENSE.txt"))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True, help="Pinned esphome-wled-fx checkout")
    parser.add_argument("--clang", type=Path, required=True, help="WASI SDK 29 clang++ executable")
    parser.add_argument("--output", type=Path, required=True, help="Standalone Wasm output path")
    args = parser.parse_args()
    build(args.source.resolve(), args.clang.absolute(), args.output.resolve())
