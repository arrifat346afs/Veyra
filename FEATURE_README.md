# Veyra Feature Checklist

This checklist compares the requested GNOME Nautilus feature set with the code currently present in this repository. It describes Veyra's implementation, not features that might be supplied separately by the Linux desktop.

**Legend:** ✅ Implemented · 🟡 Partial or limited · ❌ Not implemented

## 1. File management

Pacman installations check GitHub for a newer stable Veyra release at startup and every six hours. Settings → About → Updates also provides Check for updates, the current version, status/error feedback, Download update, Install update, and a GitHub Releases link. This section is searchable from Settings. The popup and settings share update/download state: Later hides the popup while the update remains available in About. Both show a compact download progress bar with a percentage when the package size is known, followed by a separate verification status for the published SHA-256 checksum and package identity. Clicking Install update confirms the package transaction and opens the desktop's administrator-password popup through polkit; Veyra never collects or stores the password. After authorization, `pkexec /usr/bin/pacman -U --noconfirm -- <package>` installs it without a terminal. Veyra reports success, cancellation, or failure and retains cancelled/failed downloads for retry. Restart Veyra after a successful installation. Checks, downloads, and installation waits run off the UI thread; packages and installer logs remain in the user's Veyra update cache. Requires curl, polkit, and a running graphical polkit authentication agent. Updates are never installed without clicking Install update.

| Feature | Status | Notes |
|---|---|---|
| Create files and folders | ✅ | New folder and empty text document. |
| Copy, cut, paste, and move | ✅ | Clipboard file URI support; paste copies, cut/paste moves. Ctrl+X or Cut dims file/folder icons and names in grid, list, and column views across tabs and windows. Copy or clipboard replacement clears the indicator; completed moves consume their cut entries while skipped or failed sources stay marked. |
| Rename files and folders | ✅ | Single-item rename. |
| Batch rename | ✅ | Replace and numbered/template modes, with preview. |
| Duplicate files | ✅ | Copy and paste in the same folder creates “name (copy)” and numbered copies without replacing the original. |
| Delete and restore files | ✅ | Move items to desktop Trash, restore them to their original locations, or permanently delete them. |
| Trash management | ✅ | Browse Trash, restore selected items, permanently delete selected items, or empty Trash through GIO after confirmation. Trash enumeration waits while Empty Trash runs to avoid a GVfs crash. |
| Permanent deletion | ✅ | Confirmation before deletion. |
| Undo and redo | ✅ | Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z and toolbar buttons reverse/replay create, rename, batch rename, links, copy/paste, moves, trash/restore, conflict replacements, archive creation and extraction. Permanent deletion and emptying Trash remain irreversible. |
| Create symbolic links | ✅ | Paste as link and a selected-item link wizard with a custom destination name. |
| Drag and drop | ✅ | Only the sidebar drop target is outlined, in red for Trash. Drop files on a sidebar folder or bookmark to move them there. Drop a folder on empty sidebar space to bookmark it. External file-URI drops into the pane, folders, or sidebar folders copy instead. Single- and multi-selection drags work across apps. File previews follow below and to the right of the pointer. |
| File operation progress | ✅ | Long-running operations report completed/total items and the current item name, including copy, move, trash, restore, delete, batch rename, and empty Trash. |
| File conflict handling | ✅ | Copy and move conflicts offer Replace, Skip, Keep Both, or Cancel. Same-folder copies automatically create numbered duplicates; replace keeps the previous item in Trash for undo. |

## 2. Navigation

| Feature | Status | Notes |
|---|---|---|
| Back and forward navigation | ✅ | Folder history with toolbar and keyboard shortcuts. Mouse side buttons navigate Back (MB4) and Forward (MB5) across the main window, using separate history per tab; GPUI maps the native buttons on Wayland and X11. |
| Compact navigation header | ✅ | A single toolbar spans the window above the sidebar and file pane. Sidebar, navigation, search, view and main menu icons use the theme’s primary color. Search fills the available width after Back/Forward. |
| Parent folder navigation | ✅ | Backspace shortcut. |
| Breadcrumb navigation | ✅ | Clickable path segments. |
| Editable path bar | ✅ | Double-click the path; type a path and use folder suggestions. |
| Multiple tabs | ✅ | Ctrl+T opens a tab. With multiple tabs, the strip above the path bar underlines only the active tab, without a full-width divider. Close any tab or add one from the far right; the sidebar stays in place. Tap Ctrl+Tab to switch once, or hold it to cycle at the system keyboard repeat rate. Ctrl+W closes the active tab. Open tabs and the active tab return on normal launch. Folder scroll position is remembered while browsing. |
| Multiple windows | ✅ | The three-dot menu or Ctrl+N opens an independent file-browser window at the current folder. Folder context menus open the selected folder in a new window; settings and picker windows remain available. |
| Open folders from other apps | ✅ | Set Veyra as the `inode/directory` handler to open local folders from desktop apps, or run `veyra [DIRECTORY ...]`. Explicit folders open in independent windows without restoring tabs or split panes. |
| Show in folder from other apps | ✅ | The opt-in FileManager1 service opens local folders, reveals and selects files (including hidden files) in grid, list, or column view, and handles Properties requests. It is separate from the FileChooser portal. |
| File picker selection | ✅ | Picker windows use the shared sidebar, highlight the nearest parent place for nested folders, give grid filenames room to wrap, offer a file-type dropdown, and accept double-clicked files in column view. Right-clicking a file or empty space opens picker actions, including New folder, Show hidden files, and Reload. A plain click narrows a multi-selection. Switching to a single-extension save filter updates matching file names. |
| Application menu | ✅ | The three-dot toolbar menu lists window and tab actions, open tabs, sorting choices and direction, split view controls, undo and redo, Preferences, keyboard shortcuts, Help, and About. |
| Restore last location | ✅ | Reopens the last visited folder, or the last active split view with its left and right folders, when starting the application normally. |
| Live directory updates | ✅ | Applies file operation results to the visible entries without resetting selection or scroll; the watcher picks up external changes and newly added items. |
| Keyboard shortcuts | ✅ | Choose **Keyboard Shortcuts…** from the three-dot menu. Search for an action, click its binding and press new keys. Escape cancels recording. Clear or restore one binding, or restore all defaults. Conflicting keys are flagged. Save applies changes across open windows and stores them in the XDG configuration directory under `veyra/shortcuts.json`. Shortcuts listed here are defaults. |
| Recent files | ✅ | Sidebar view records up to 100 files opened directly or with an application and keeps the list across launches. Missing files are omitted. |
| Starred files | ✅ | Toggle Starred from an item’s context menu; the sidebar view persists starred files and folders across launches. |
| Hidden files | ✅ | Toggle dotfiles with Ctrl+H or the context menu; preference is stored. |
| Context menus | ✅ | Actions follow the target: archive extraction appears for a supported archive, new tab/window actions for a single folder and sidebar locations, and batch actions for multiple selected items. File and folder menus include Copy for file transfer and Copy Path for copying the filesystem path as text. Empty-space and Trash menus provide directory-level actions. |

### Choose Veyra for desktop folder actions

Install the updated Veyra binary and desktop entry. Refresh or remove any outdated user `veyra.desktop` override in `${XDG_DATA_HOME:-$HOME/.local/share}/applications`. Back up your user MIME associations before running `gio mime inode/directory veyra.desktop`. Check both `gio mime inode/directory` and `xdg-mime query default inode/directory`; neither default is set by the installer.

For browser **Show in folder** and other FileManager1 actions, opt in separately. Check `${XDG_DATA_HOME:-$HOME/.local/share}/dbus-1/services/` and, if set, `$XDG_RUNTIME_DIR/dbus-1/services/` for any service declaring `Name=org.freedesktop.FileManager1`. Leave another provider's user or runtime override intact. Otherwise, save [the activation template](integration/org.freedesktop.FileManager1.service.in) as `org.freedesktop.FileManager1.service` in the user service directory, replacing `@BINARY@` with the quoted absolute path to the installed binary (for example, `"/usr/bin/veyra"` or the expanded path to `~/.local/bin/veyra`, not an AppImage mount path). Do not change the system provider. If the old provider still owns the name or the bus still activates it, sign out and back in.

To undo, restore your MIME associations and remove only the Veyra user service file. Sign out and back in if Veyra still owns the live name. Apps that name a particular file manager and websites barred from opening local paths are unaffected.

## 3. Sidebar and bookmarks

| Feature | Status | Notes |
|---|---|---|
| Home and standard folders | ✅ | Home, Desktop, Documents, Downloads, Pictures, Music, Videos, and filesystem root. Selection highlights the row and uses the theme’s primary color for its label without changing the icon color. |
| Custom bookmarks | ✅ | Persistent app-owned bookmarks with theme-accent folder icons; first run can import GTK bookmarks. |
| Add bookmarks | ✅ | Context menu or drag a folder to empty space in the sidebar. |
| Remove bookmarks | ✅ | Remove control appears when hovering over a bookmark row. |
| Open sidebar locations in a new tab or window | ✅ | Right-click a place or bookmark to open it in a new tab or window. |
| Rename bookmarks | ✅ | Rename from a bookmark's context menu; custom names persist with the bookmark. |
| Sidebar bookmark context actions | ✅ | Right-click a bookmark to open it, unpin, rename it, choose a custom icon, move it up or down, add a separator, launch Baobab for disk usage when installed, or open Properties. Disk Usage falls back to Properties if Baobab is unavailable. |
| Reorder places and bookmarks | ✅ | Drag any sidebar place or bookmark to a new position, or move a bookmark up/down from its context menu; order persists across launches. |
| Sidebar separators | ✅ | Add or remove a persistent separator below a bookmark from its context menu. |
| Mounted drives | ✅ | GIO-mounted locations with local paths appear in the sidebar. |
| Removable devices | ✅ | GIO drives and volumes appear, including unmounted media, with mount, unmount, and safe eject actions where supported. |
| Network locations | ✅ | Settings → Devices connects SMB, SFTP, and WebDAV servers and sets up Google Drive through rclone. Connected mounts and supported GNOME Online Accounts file volumes appear in the sidebar. |
| Trash shortcut | ✅ | Sidebar entry opens the GIO Trash location. |

## 4. File views

Native rendering first tries hardware Vulkan without initializing unused OpenGL drivers. If it cannot configure the window, startup retries the existing Vulkan/OpenGL selection (including software rendering); windows share the chosen context, and device-loss recovery keeps its existing hardware-only policy. `WGPU_BACKEND` can explicitly select a backend for diagnosis. See [idle-memory findings and reproduction](docs/idle-memory.md) for measured results, memory-counter caveats, compatibility limits, and the isolated benchmark script.

| Feature | Status | Notes |
|---|---|---|
| Grid view | ✅ | Scroll with the wheel or drag the pane's scrollbar. |
| List view | ✅ | Scroll with the wheel or drag the pane's scrollbar. |
| Expandable folders in list view | ✅ | Click a folder row's disclosure chevron to show its children inline. Double-click still opens the folder. |
| Icon zoom controls | ✅ | Adjustable content icon size, including keyboard shortcuts. |
| File thumbnails | ✅ | Images/GIFs are decoded internally; SVG, video, PDF and Office documents have direct renderers, with registered desktop thumbnailers for additional formats. Previews retain their aspect ratio. Returning to a tab reuses recent decoded previews while checking for file changes, without replaying the folder fade. |
| Custom folder icons | ✅ | Choose an image in Veyra's file picker or reset the icon from a folder's context menu; choices persist per folder. |
| File type icons | ✅ | Uses Papirus icons selected from the system MIME database, with generic fallbacks. Icon lookup and loading are separate from generated thumbnails. |
| File sorting | ✅ | Name, size, modified time, or type. |
| Reverse sorting | ✅ | Sort direction toggle. |
| Folders-first sorting | ✅ | Preference. |
| File metadata columns | ✅ | Right-click the list header to show or hide Size, Type, Modified, and Permissions columns. Choices are saved. |
| Selection information | ✅ | The bottom-right footer shows the selected item's name and size, or the selected item count and combined file size. |

## 5. Search

| Feature | Status | Notes |
|---|---|---|
| Filename search | ✅ | Live, case-configurable substring search; Ctrl+F focuses the search field. |
| Recursive folder search | ✅ | Entering a query searches the current folder and its descendants. |
| File type filters | ✅ | Search with `type:pdf` or a category such as `type:image`, `type:audio`, `type:video`, or `type:document`. |
| Date filters | ✅ | Search with `modified:7d`, `modified:24h`, or `modified:30m` to limit results by modification age. |
| Indexed content search | 🟡 | `content:word` scans common text files on demand (up to 1 MiB per file); no persistent index is built. |
| Recent file search | ✅ | A query filters the Recent and Starred lists without treating these virtual locations as directories. |
| Multiple search filters | ✅ | Combine a filename term and `type:`, `modified:`, and `content:` filters in one query. |

Search operators can be combined, for example `invoice type:pdf modified:30d`. Content search is limited to common text and source formats and reads matching files on demand.

## 6. File properties

| Feature | Status | Notes |
|---|---|---|
| File properties | ✅ | Properties opens with a preview, name, type, size and dates. Open with chooses the default application. Expand Advanced properties for permissions, ownership, filesystem, image dimensions and embedded metadata when available through ExifTool. |
| File location | ✅ | Location shows the containing folder. Use the copy button to copy its full path. |
| Creation/modification information | ✅ | Modified and created timestamps are displayed; unsupported creation time is shown as unavailable. |
| Folder size | ✅ | Directory contents are scanned in the background and file sizes are summed recursively. |
| Owner and group | ✅ | User and group names are shown, with numeric IDs when names cannot be resolved. |
| File permissions | ✅ | Unix mode bits are displayed and owner, group and other read/write/execute bits can be toggled. |
| Executable permission | ✅ | Properties includes an Allow executing file as program switch alongside the detailed permission toggles. Enabling it adds owner execute permission; disabling it removes execute permission for everyone. |
| Run AppImages | ✅ | Executable `.AppImage` files have a Run context-menu action and launch directly with Enter, double-click, or Open. Non-executable AppImages explain how to enable execution in Properties instead of asking for a default application. Files launch directly without a shell, from their containing folder. |
| Default application selection | ✅ | Set Default Application or the Open with “Always use for this file type” switch updates the system MIME association; Enter, double-click, context-menu Open, and quick-preview Open use the native file’s MIME default rather than a `file://` handler. AppImages launch directly when executable. |
| Filesystem information | ✅ | Filesystem type appears in Properties; the File system sidebar entry shows a used-space percentage and progress bar. |

## 7. Archives

| Feature | Status | Notes |
|---|---|---|
| Compress files and folders | ✅ | Select files or folders, then choose Compress… from the context menu. |
| Create ZIP archives | ✅ | Creates recursive ZIP archives with file and folder structure preserved. |
| Create TAR archives | ✅ | Creates uncompressed TAR archives with file and folder structure preserved. |
| Extract archives | ✅ | Extracts ZIP and TAR variants directly; common additional formats use installed 7z or bsdtar backends. |
| Select extraction destination | ✅ | Extract to… prompts for a new destination-folder path; existing folders are never overwritten. Opening an archive uses its default application. |
| Additional archive formats through backends | ✅ | Supports common 7z, RAR, CAB, ISO, CPIO, AR, DEB, RPM, JAR, and compressed formats when installed 7z or bsdtar supports them. |

## 8. Network

| Feature | Status | Notes |
|---|---|---|
| SMB shares | ✅ | Connect to Server mounts SMB shares through GIO/GVfs. |
| SFTP connections | ✅ | Connect to Server mounts SFTP locations through GIO/GVfs. |
| FTP connections | ❌ | Not implemented. |
| WebDAV | ✅ | Connect to Server accepts `dav://` and `davs://` addresses through GIO/GVfs. |
| Remote filesystem browsing | ✅ | GVfs FUSE paths are browsed in the existing file views when the backend provides a local path. |
| Network mounts | ✅ | Connected GIO mounts appear in the sidebar with unmount and eject controls when supported. |
| Online accounts integration | ✅ | Google Drive uses rclone OAuth in Settings; supported GNOME Online Accounts file volumes appear through GIO. |
| Credential storage integration | ❌ | Not implemented. |

## 9. Devices

| Feature | Status | Notes |
|---|---|---|
| USB drive support | ✅ | GIO discovers volumes attached to drives, including unmounted volumes. |
| External HDD/SSD support | ✅ | GIO discovers drives and their volumes. |
| Partition browsing | ✅ | Volumes are listed separately and can be mounted and browsed. |
| Mount and unmount | ✅ | Sidebar controls use GIO mount operations. |
| Safe eject | ✅ | Sidebar eject actions use GIO and stay busy until completion. |
| Android MTP support | ✅ | GIO MTP volumes can be mounted and browsed when the GVfs MTP backend and FUSE path are installed. |
| Camera support | ❌ | Not implemented. |
| Storage information | ✅ | Mounted volumes show capacity and free space when the filesystem reports both values. |

## 10. Preview

| Feature | Status | Notes |
|---|---|---|
| Image thumbnails | ✅ | Built-in raster/GIF decoding and a dedicated SVG renderer shared by files and embedded AppImage icons; previews preserve source aspect ratio. |
| Video thumbnails | ✅ | Generates a video frame directly with FFmpeg; installed desktop thumbnailers remain a fallback. |
| Document thumbnails | ✅ | Generates the first PDF page with Poppler and Office document pages with LibreOffice; installed desktop thumbnailers handle additional formats. |
| Thumbnail caching | ✅ | Veyra cache under the XDG cache directory; clear generated previews from Behaviour settings. |
| Quick preview | ✅ | Space opens a borderless preview that follows the file manager’s corner radius and opacity settings. Includes file information, Open file, a position counter and fullscreen. Browse using the side arrows or Left/Right keys. Space or Escape closes it. |
| Image preview | ✅ | Fit, zoom presets, and rotation in Quick Preview. Rotating the preview leaves the original unchanged. |
| PDF preview | ✅ | Multi-page preview uses Poppler when installed. |
| Text preview | ✅ | Read-only, bounded text preview. |
| Audio preview | ✅ | Space-bar preview identifies audio files and offers playback in the system's associated media application. |
| Video preview | ✅ | Shows a frame preview when FFmpeg is installed and offers playback in the associated media application. |

## 11. Customization

| Feature | Status | Notes |
|---|---|---|
| Default view preferences | ✅ | Grid/list/column choice is persisted; the selected choice uses the primary button style. |
| Icon sizing | ✅ | Adjustable and persisted. |
| Interface density | ✅ | Spacious, Comfortable, and Compact choices in Appearance settings. |
| Settings choice layout | ✅ | Settings descriptions wrap within their row while choice buttons retain enough width to keep all options visible. |
| Settings sidebar | ✅ | Search and page navigation use icon cards with descriptions and a selected state; an icon closes the settings window. Shapes follow the saved corner radius. |
| Material motion and corners | ✅ | Shared motion policy uses GPUI's time-based animations and reduced-motion support. Appearance settings offer System Default (reads GNOME's animation setting or the desktop portal's reduced-motion preference, falling back to motion enabled), Enabled, and Disabled. Menus, dialogs, path suggestions, directory changes, settings panels, and quick preview use brief fades or subtle slides; tooltips, notifications, switches, and tab indicators use GPUI Kit motion. Corner radius follows the saved value, including 0 for square corners. |
| Popup backdrop blur and transparency | ✅ | Context menus, dropdowns, dialogs, and popup notices use the same Window opacity setting as the main background. Popup blur and Foreground opacity remain separate. |
| Menu highlights | ✅ | Context menus and toolbar popup menus use the current theme's primary background and matching foreground for hovered and keyboard-selected rows. Disabled rows stay muted. |
| Sorting preferences | ✅ | Sort key, direction, and folders-first behavior are supported. |
| Thumbnail preferences | ✅ | Thumbnail display can be toggled. |
| Hidden-file visibility | ✅ | Toggle is available and persisted. |
| Custom folder icons | ✅ | Choose or reset an image icon per folder from its context menu and Veyra's file picker. |
| System light/dark theme | 🟡 | Built-in light/dark choices and custom JSON themes; choosing Custom reveals the JSON import directly below Theme. Automatic system-theme following is not evident. |
| Keyboard navigation | ✅ | Selection and navigation support keyboard controls. |
| Accessibility support | 🟡 | Some controls have labels and keyboard handling; a complete accessibility audit/support layer is not evident. |
| Localization | ❌ | No translation/localization framework or translated strings found. |

## 12. Extensions

| Feature | Status | Notes |
|---|---|---|
| Nautilus scripts | 🟡 | Executable scripts in `~/.local/share/nautilus/scripts` appear in a Scripts submenu; nested script folders are not yet grouped into nested menus. |
| Extension API | ❌ | No Veyra extension API. |
| Custom context-menu actions | ✅ | Executable user scripts in `~/.local/share/nautilus/scripts` appear in a Scripts submenu and receive selected paths as arguments plus Nautilus-compatible environment variables. |
| Open in Terminal integration | ✅ | Context menu launches an available external terminal in the selected local folder, including Kitty, GNOME Terminal, and Konsole when the XDG launchers are unavailable. |
| Third-party Git integrations | ❌ | No Git status/actions integration. |
| Application integrations | 🟡 | Opens files with system applications; Open with can optionally save the chosen app as the default handler for a single file's type. Veyra refreshes its XDG Desktop Portal picker on startup. New dialogs use the updated executable without restarting the desktop portal or closing existing dialogs. Changing or repairing portal configuration can still require Apply change. Disabling Veyra restores the previous chooser preference. No general application extension system. |

## How this was assessed

The checklist was assessed from the repository implementation and its existing README. A feature marked partial may depend on desktop utilities or providers installed on the host. “Not implemented” means no corresponding Veyra functionality was found in this codebase.

## Requested capability checklist

This section tracks the requested capability list. Status reflects Veyra itself; a desktop service or external application may provide related behavior without making it an implemented Veyra feature.

**Legend:** ✅ Implemented · 🟡 Partial or limited · ❌ Not implemented

### High priority

| Feature | Status | Notes |
|---|---|---|
| Connect to Server for SMB, SFTP, and WebDAV | ✅ | Settings → Devices contains the server-address form with username and masked password fields; GIO mounts supported addresses, then the connection appears in the sidebar. |
| Online account drives | ✅ | Settings → Devices connects Google Drive through rclone using a user-created Google OAuth Desktop client ID and secret. Browser authorization adds a Google Drive row to the sidebar, and mounting makes it browsable; the row can remount after app restart. Settings → Devices offers Unmount and a confirmed Remove account action that unmounts first and forgets Veyra’s saved credentials without deleting cloud files. The sidebar right-click menu offers Mount/Unmount and Account settings. Other providers with a GVfs Files backend continue to use GNOME Online Accounts. Requires rclone and FUSE for Google Drive. |
| USB mount, unmount, and eject controls | ✅ | Sidebar device menus mount unmounted volumes and unmount or eject mounted ones through GIO. |
| Drive and partition discovery | ✅ | The GIO volume monitor lists user-accessible volumes and mounts, plus removable drives without mounted media. The internal system drive is represented by File system instead of an unmountable drive row. |
| Storage capacity and free-space display per device | ✅ | Mounted volumes show capacity and free space when reported by GIO. |
| Android MTP device browsing | ✅ | GIO MTP volumes use the existing file views through their GVfs FUSE paths. |
| Remote file copy, move, and deletion | ✅ | GVfs FUSE paths use GIO for recursive copying and deletion; moves use GIO with a copy/delete fallback when a backend cannot rename. |

Remote browsing and transfers require the matching GVfs protocol backend and `gvfs-fuse`. If a mount has no browsable local path, Veyra reports that limitation instead of silently opening an empty folder. Drive operations depend on what GIO reports as supported by the device.

### Medium priority

| Feature | Status | Notes |
|---|---|---|
| Dual-pane / split file browsing | ✅ | F3 toggles two independently browsable panes in the current tab; Ctrl+F3 switches the active pane. Each pane keeps its folder, history, selection, and scroll position. Sidebar, path bar, keyboard shortcuts, and file actions target the active pane; files can be dragged between panes. The active split and both folder paths return on normal launch. Switching panes clears the search field; closing the split keeps the active pane. |
| Git branch and modification status indicators | ❌ | Not implemented. |
| Persistent full-text search index | 🟡 | Content search scans supported text files on demand; no persistent index is built. |
| Quick file-type and size filtering controls | 🟡 | Search supports file-type filters; no size filter controls were found. |
| Folder comparison and synchronization | ❌ | Not implemented. |
| Plugin and extension system | ❌ | No Veyra extension API or plugin loader. |
| Keyboard shortcut customization | ❌ | Shortcuts are built in; no customization interface was found. |
| Audio/video playback inside Quick Preview | 🟡 | Audio is identified and video can show a still frame; playback opens the system's associated media application. |
| Localization / translation support | ❌ | No translation framework or translated strings were found. |

### Optional

| Feature | Status | Notes |
|---|---|---|
| Cloud account integration | ❌ | Not implemented. |
| File tagging and color labels | ❌ | Starred items are supported, but tags and color labels are not. |
| Duplicate file finder | ❌ | Same-folder copy can create a duplicate; there is no duplicate detection/finder. |
| Checksum calculation and verification | ❌ | Not implemented in the app. |
| Visual disk usage analyzer | 🟡 | The filesystem sidebar shows used-space percentage, but there is no visual analyzer of folder or disk contents. |
| Saved searches | ❌ | Not implemented. |
| Per-folder custom view configuration | ❌ | View preferences are not stored per folder. |
| Session restoration for all tabs and windows | 🟡 | Open tabs and the active tab are restored on normal launch, along with the active split and its two folders. Other windows are not restored. |
| Automatic system theme detection | 🟡 | Light/dark choices and custom themes exist; automatic system-theme following is not implemented. |
| Nested Nautilus script submenus | 🟡 | Scripts are listed in a submenu; nested script directories are not shown as nested menus. |
