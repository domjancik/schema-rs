use schema_studio_extensions::{BOTH, Manifest, Platform, Registry};

fn provider(id: &'static str) -> Manifest {
    Manifest {
        id,
        title: id,
        command: id,
        version: "1.2.3",
        api: (1, 2),
        schema: 1,
        requires: &[],
        platforms: BOTH,
    }
}

#[test]
fn platform_rejection_is_transitive_and_order_independent() {
    let disk = Manifest {
        platforms: &[Platform::Desktop],
        ..provider("vendor.disk")
    };
    let files = Manifest {
        requires: &["vendor.disk"],
        ..provider("vendor.files")
    };
    let panel = Manifest {
        requires: &["vendor.files"],
        ..provider("vendor.assets")
    };
    for list in [[disk, files, panel], [panel, files, disk]] {
        let web = Registry::discover(&list, Platform::Browser, &[], &[]);
        let desktop = Registry::discover(&list, Platform::Desktop, &[], &[]);
        for module in list {
            assert!(!web.registered(module.id));
            assert!(web.issue(module.id).is_some());
            assert!(desktop.enabled(module.id));
        }
    }
}
#[test]
fn temporary_mounts_recover_but_disabled_dependencies_remain_off() {
    let a = provider("vendor.source");
    let b = Manifest {
        requires: &["vendor.source"],
        ..provider("vendor.b")
    };
    let c = Manifest {
        requires: &["vendor.b"],
        ..provider("vendor.c")
    };
    let mut host = Registry::discover(&[c, b, a], Platform::Browser, &[], &[]);
    host.mount([(a.id, "Newer schema".into())].into());
    assert!(!host.enabled(c.id));
    assert!(host.issue(c.id).unwrap().contains(b.id));
    host.mount(Default::default());
    assert!(host.enabled(c.id));
    assert!(host.set(a.id, false).is_err());
    host.mount([(b.id, "Newer schema".into())].into());
    host.set(a.id, false).unwrap();
    host.mount(Default::default());
    assert!(!host.enabled(b.id) && !host.enabled(c.id));
    assert!(host.set(c.id, true).is_err());
    host.select([a.id, c.id].into());
    assert!(host.enabled(a.id) && !host.enabled(c.id));
}
#[test]
fn reject_collisions_before_exposing_actions() {
    let core = Manifest {
        command: "builder",
        title: "Builder",
        ..provider("schema.builder")
    };
    let duplicate = provider("vendor.duplicate");
    let list = [
        Manifest {
            command: "builder",
            ..provider("vendor.a")
        },
        Manifest {
            command: "undo",
            ..provider("vendor.b")
        },
        Manifest {
            title: "Stack",
            ..provider("vendor.c")
        },
        Manifest {
            title: "Notes",
            ..provider("vendor.d")
        },
        Manifest {
            title: "Notes",
            ..provider("vendor.e")
        },
        Manifest {
            api: (2, 3),
            ..provider("vendor.future")
        },
        Manifest {
            requires: &["vendor.g"],
            ..provider("vendor.f")
        },
        Manifest {
            requires: &["vendor.f"],
            ..provider("vendor.g")
        },
        duplicate,
        duplicate,
        core,
    ];
    let host = Registry::discover(&list, Platform::Browser, &["Stack"], &[core]);
    for m in list {
        assert_eq!(host.enabled(m.id), m.id == core.id);
        assert_eq!(host.issue(m.id).is_some(), m.id != core.id);
    }
}
