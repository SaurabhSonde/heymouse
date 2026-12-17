# Code style

Most of the style is set by tools, so you rarely need to think about it: run the formatter and the linter, and follow what the code around you already does. This page covers what the tools don't.

## Everywhere

- `.editorconfig` sets the basics: UTF-8, LF line endings, a final newline, two spaces (four for Rust, Python and the GNOME Shell extension).
- Write for the person reading the code next. Comments say why, not what, and every module or file starts with a short comment that says what it's for.
- Text that people see in the app, the extension or the website is plain, friendly English: full sentences, sentence case, no jargon. Say "Pointer speed", not "DPI scalar".
- Keep a change focused. Don't reformat or rename things you aren't changing.

## Rust (service, protocol, tools and the app's backend)

- Format with `rustfmt` (`cargo fmt --all`), using the default settings.
- `cargo clippy --all-targets -- -D warnings` must pass. The workspace turns on all of clippy's default lints and forbids `unsafe` code.
- Start each module with a `//!` comment that explains what it does. Give public items a `///` comment.
- Return errors as an enum with a variant per case (see `LoadError` in `crates/heymouse-config`), not as strings. Don't `unwrap()` or `expect()` on anything that can fail at run time, like device reads, files or D-Bus calls. They're fine in tests.
- `hidpp` stays pure: it builds and parses HID++ reports and never opens a device. Device access lives in `heymoused`.
- Put unit tests in a `#[cfg(test)] mod tests` at the bottom of the file they test.
- Add a dependency only when it earns its place, pin it to a stable release, and never use alpha, beta or release-candidate versions.

## TypeScript and React (settings app and website)

- TypeScript in strict mode. `npm run build` type checks before it builds, and it must pass.
- Two spaces, double quotes and semicolons, as in the existing files.
- Function components with hooks. One component per file for anything shared; files are named in kebab-case (`side-panel.tsx`), components in PascalCase (`SidePanel`).
- Import app code with the `@/` alias (`@/components/toggle`), not with long relative paths.
- Style with Tailwind classes and the theme's tokens in `src/index.css` (like `text-acc-ink` or `bg-acc/10`), not hard-coded colors, so light and dark mode both work.
- Use the shadcn/ui components in `src/components/ui`. Add a new one with the shadcn CLI, the official way, and only the components you use. Don't hand-write a copy.
- Every screen works in light and dark mode, at narrow widths, and with reduced motion turned on.
- Keep corners rounded and spacing on the existing scale, so screens stay even.

## GNOME Shell extension

- The source is written as ES modules for GNOME 45 and newer. `legacy.py` turns it into the older format for GNOME 42 to 44, so stay within what that script understands: `import X from 'gi://X'`, `export`, and one `Extension` class.
- Four spaces, single quotes and semicolons, following GNOME Shell's own style.
- Put pure logic in `logic.js` and test it in `tests/logic.test.mjs`.
- The extension only talks to `app.heymouse.Daemon1` and sends nothing but the focused app's id. Keep it that way.

## Shell scripts

- Start with `#!/usr/bin/env bash` and `set -euo pipefail`.
- The package scripts in `packaging/linux` are the exception: the package managers run them with `/bin/sh`, so they're plain POSIX `sh`.
- Quote every variable, and keep scripts working on Ubuntu 22.04.

## Commits and pull requests

- Write the commit title as what the change does, in the imperative, like "Keep the scroll mode after a reconnect". Keep it under about 72 characters.
- Pull requests are squash-merged, so the pull request title becomes the commit on `main`. Make it read well on its own.
