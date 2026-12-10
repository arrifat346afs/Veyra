# Repository implementation guidance

These instructions apply to future work in this repository. Read the relevant
modules and their callers before editing them.

## File and module ownership

- Give each source file one clear responsibility. Use a directory when a feature
  needs several files, with `mod.rs` limited to registration and the small public
  interface. Do not collect unrelated features in a generic folder or file.
- Before adding a feature or changing an older one, inspect its current file and
  nearby modules for mixed responsibilities. If two or more cohesive functions
  serve a different responsibility from the file's main purpose, move that group
  into a named module and leave a small integration call behind.
- Keep a file together when its functions all serve one cohesive purpose, even if
  it is long. Do not split files just to meet a line count or wrap one trivial
  function in a new module.
- Separate file type icons, generated thumbnails, and the component that chooses
  between them. Apply the same boundary to other data, service, state, and UI
  layers: each owns its own work, and the caller composes them explicitly.
- Prefer moving existing code and preserving behavior during a separation. Check
  all callers and tests, remove stale imports, and avoid rewriting the same
  feature logic in multiple files. Keep public APIs as narrow as practical.
- When a file is repeatedly edited for unrelated features, treat that as a sign
  to review its boundaries before the next change. Record the ownership in
  module names and comments where it is not obvious.

## Existing boundaries to review when touched

- `src/places.rs` currently contains place discovery, row/dialog UI, and mount
  operations. Keep those responsibilities distinct in the next places change.
- `src/settings/google_drive.rs` currently contains rclone configuration and
  process work alongside settings UI. Move service work into `src/services/`
  when changing that integration.
- `src/services/portal_setup/mod.rs` combines environment discovery, file
  installation, inspection, and restart handling. Split a cohesive group when
  changing one of those workflows; preserve the portal setup tests.

## Adding features

- Before implementing or reimplementing a feature, look for an existing implementation in nautilus File Manager or the kde file manager and study the relevant code or documentation. If it is unavailable, inspect a suitable established example and the closest pattern in this repository. Use examples to inform the design, then adapt and verify the approach against this app's architecture and requirements rather than copying blindly.
- Implement each new feature in its own focused source file or module. Keep feature UI, state, and behavior together in that feature module where practical.
- Touch existing files only for the smallest necessary integration points, such as registering a module, adding a feature state field, or mounting the feature component in the app.
- Do not place new feature UI inside an unrelated existing component, toolbar, file row, or folder view. Mount it at the appropriate location through a small, explicit integration call.
- Update `FEATURE_README.md` whenever a feature is added, changed, or removed so its status and notes match the code.

## Reusable components and functions

- Build UI from reusable components. Give each meaningful UI region a focused component function in its feature module instead of embedding a large one-off UI tree in an unrelated render function.
- When a feature needs multiple related UI pieces, split them into small component functions that can be composed and reused. Pass state and callbacks explicitly so components do not duplicate behavior.
- Keep non-UI functions focused and reusable as well: extract shared behavior into named helpers instead of repeating logic or growing large functions.
- Avoid abstractions that add indirection without reuse. Reuse should come from clear component boundaries and shared behavior, not from wrapping trivial one-use expressions unnecessarily.
- Keep names, ownership, and responsibilities clear; prefer small feature-specific modules over broad changes to existing files.
