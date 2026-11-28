// SPDX-License-Identifier: GPL-3.0-only
// Bridge for the separately built WLED-derived renderer.
// Copyright notices remain in the unchanged renderer sources.
#include <cstdint>
#include <cstddef>
#include <cstring>
#include "wf_engine.h"
#include "wf_audio.h"

using namespace esphome::wled_fx;

static Engine engine;
static bool initialized;
static char current_name[96];
static char message[128];

class Input final : public AudioSource {
 public:
  AudioData frame;
  bool active{false};
  const AudioData &data() const override { return frame; }
  bool has_data() const override { return active; }
};
static Input input;
static_assert(offsetof(AudioData, fft_result) == 6 && offsetof(AudioData, my_magnitude) == 28);

#define EXPORT(name) extern "C" __attribute__((export_name(#name)))

EXPORT(abi_version) uint32_t abi_version() { return 3; }

EXPORT(palette_count_v2) uint32_t palette_count_v2() { return palette_count(); }
EXPORT(palette_name_v2) const char *palette_name_v2(uint32_t id) {
  return id < palette_count() ? PALETTE_NAMES[id] : nullptr;
}

EXPORT(effect_count) uint32_t effect_count() {
  return EffectRegistry::count();
}

EXPORT(effect_meta) const char *effect_meta(uint32_t index) {
  const auto *info = EffectRegistry::at(index);
  return info == nullptr ? nullptr : info->metadata;
}

EXPORT(effect_dimensions) uint32_t effect_dimensions(uint32_t index) {
  const auto *info = EffectRegistry::at(index);
  if (info == nullptr) return 0;
  return (effect_runs_1d(*info) ? 1 : 0) | (effect_runs_2d(*info) ? 2 : 0);
}

EXPORT(effect_name_ptr) const char *effect_name_ptr(uint32_t index) {
  const auto *info = EffectRegistry::at(index);
  if (info == nullptr) return nullptr;
  effect_name(*info, current_name, sizeof(current_name));
  return current_name;
}

EXPORT(init) int init(uint32_t w, uint32_t h, uint32_t effect, uint32_t seed) {
  if (initialized || w == 0 || h == 0 || w > 512 || h > 512 || w * h > 512) return 0;
  const auto *info = EffectRegistry::at(effect);
  if (info == nullptr || (h <= 1 ? !effect_runs_1d(*info) : !effect_runs_2d(*info))) return 0;
  platform_seed_random(seed);
  set_audio_source(&input);
  engine.set_frame_time(23);
  initialized = engine.init(w, h) && engine.set_effect_index(effect);
  return initialized;
}

EXPORT(controls) void controls(uint32_t sliders, uint32_t toggles) {
  engine.set_speed(sliders);
  engine.set_intensity(sliders >> 8);
  engine.set_custom1(sliders >> 16);
  engine.set_custom2(sliders >> 24);
  engine.set_custom3(toggles & 31);
  engine.set_check1(toggles & 32);
  engine.set_check2(toggles & 64);
  engine.set_check3(toggles & 128);
  engine.set_palette(toggles >> 8);
}

EXPORT(controls_masked) void controls_masked(uint32_t sliders, uint32_t toggles, uint32_t mask) {
  if (mask & OVERRIDE_SPEED) engine.set_speed(sliders);
  if (mask & OVERRIDE_INTENSITY) engine.set_intensity(sliders >> 8);
  if (mask & OVERRIDE_CUSTOM1) engine.set_custom1(sliders >> 16);
  if (mask & OVERRIDE_CUSTOM2) engine.set_custom2(sliders >> 24);
  if (mask & OVERRIDE_CUSTOM3) engine.set_custom3(toggles & 31);
  if (mask & OVERRIDE_CHECK1) engine.set_check1(toggles & 32);
  if (mask & OVERRIDE_CHECK2) engine.set_check2(toggles & 64);
  if (mask & OVERRIDE_CHECK3) engine.set_check3(toggles & 128);
  if (mask & OVERRIDE_PALETTE) engine.set_palette(toggles >> 8);
}

EXPORT(set_colors) void set_colors(uint32_t primary, uint32_t secondary, uint32_t tertiary) {
  engine.set_primary_color(primary);
  engine.set_secondary_color(secondary);
  engine.set_tertiary_color(tertiary);
}

EXPORT(text_ptr) char *text_ptr() { return message; }
EXPORT(set_text) void set_text() {
  message[sizeof(message)-1] = 0;
  engine.set_text(message);
}

EXPORT(audio_input) AudioData *audio_input(uint32_t active) {
  input.active = active != 0;
  return &input.frame;
}

EXPORT(adjust_color_v3) uint32_t adjust_color_v3(uint32_t packed, uint32_t shift) {
  CRGBW color(packed);
  adjust_color(color, shift & 255, (shift >> 8) & 255, (shift >> 16) & 255);
  return color.color32;
}

static uint32_t image_pixels[512];

EXPORT(image_pixels_v3) uint32_t *image_pixels_v3() { return image_pixels; }

EXPORT(blur_image_v3) int blur_image_v3(uint32_t width, uint32_t height, uint32_t amount) {
  if (!width || !height || width > 512 || height > 512 || width * height > 512) return 0;
  Canvas canvas;
  Segment segment;
  if (!canvas.allocate(width, height) || !segment.set_canvas(&canvas)) return 0;
  std::memcpy(canvas.pixels(), image_pixels, sizeof(uint32_t) * canvas.size());
  if (amount < 24 && height > 1) segment.blur_rows(amount);
  else segment.blur(amount);
  std::memcpy(image_pixels, canvas.pixels(), sizeof(uint32_t) * canvas.size());
  return canvas.guards_intact();
}

EXPORT(draw) const uint32_t *draw(uint32_t milliseconds) {
  if (!initialized) return nullptr;
  engine.render(milliseconds);
  return engine.canvas().guards_intact() ? engine.canvas().pixels() : nullptr;
}
