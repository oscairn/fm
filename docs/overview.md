# Oscairn FM

Oscairn FM (`org.oscairn.fm`) is an 8-operator FM synthesizer capable of classic crystalline electric pianos, metallic bells, punchy basses, and rich, evolving modern pads.

## What it does

Going well beyond classic 4- and 6-operator FM, Oscairn FM combines eight operators with spectral waveforms and a built-in resonant filter:

- **Classic FM keys & percussion** — bell-like electric pianos, tines, clavs, marimbas, tubular bells, and snappy FM basses.
- **Modern harmonic & formant textures** — evolving pads, choir-like formants, and aggressive metallic leads using non-sine operator waveforms.
- **Expressive live morphing** — macro controls for modulation depth, ratio shift, texture, and envelope shaping let you transform a patch in real time.

## How it works

Each voice runs an 8-operator stereo FM engine with sample-accurate timing:

1. **8 operators & 7 spectral forms** — every operator can generate a pure sine wave or richer harmonic spectra (all harmonics, odd harmonics, and resonant shapes with adjustable skirt/spread and formant resonance), with independent ratio/fixed frequency, detune, velocity sensitivity, key scaling, and multi-stage level envelope.
2. **88 routing algorithms** — flexible carrier/modulator topologies with adjustable operator feedback.
3. **Pitch & voice LFO** — dedicated pitch envelope, pitch key follow, and a multi-waveform voice LFO (triangle, saw down, saw up, square, sine, sample & hold) with delay, fade-in, and normal or extended speed ranges that can modulate pitch, amplitude, and filter cutoff.
4. **Filter & stereo imaging** — resonant filter with its own envelope, plus stereo panning (alternate, random, and key-scaling pan) and key-on delay with optional tempo sync.
5. **Performance macros & controller boxes** — quick macro offsets for modulation depth, ratio shift, attack, decay, sustain, release, and texture, plus assignable controller routings.

## Models & customization

Oscairn FM includes the built-in **Oscairn** model (`org.oscairn.fm.neutral`), so it works out of the box with no extra packages.

You can install additional voicing models via RFC 0052 model packages (stored under `Items/org.oscairn.fm.model/`) or create your own JSON model file to customize carrier and modulator level curves, feedback scaling, envelope timing, velocity sensitivity, and filter response.

## Further reading

- [Parameters reference](parameters.md) — CLAP parameters and real-time controls.
- [Models](models.md) — how FM models work and how to install or author your own.
- [Repository README](../README.md) — building from source and developer documentation.
