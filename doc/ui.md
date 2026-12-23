# user ui
The UI docs, one file per screen or area, each the current state only. Read this index, then only the file (and
section) the task names. Mockups: [mockups/](mockups/README.md). Code: `crates/app/src` ([architecture.md](architecture.md), UI).
What was replaced is kept in [history/](history/) (not read by default).

| File | What it covers | Read when |
| --- | --- | --- |
| [ui/shell.md](ui/shell.md) | language, design decisions, hints (text on hover), the TUI look and controls, start screen, top bar and project menu, the title bar, the project folder, tabs, setup list, list / detail lists, the resizable side list, scrolling with the middle mouse button, sortable tables, drag to paint, "Read files" buttons, the avatar setup editors in general, platform targets | any UI work that touches shared widgets, the layout or the look; a new page |
| [ui/inputs.md](ui/inputs.md) | the Inputs tab: model, additional models (modes, bones, offset, placement preview, change), textures, Unity project, read one input again, collections, what a read changed | inputs, reading, additional models |
| [ui/meshes.md](ui/meshes.md) | Meshes & variants: Base and variants, On / Off, Full / Decimated, Visible / Hidden, Quest, a mesh's toggle icon; meshes that are Off across the pages, the hidden-entries note, "no longer in the model" lists; the in-game state (task 132) | the meshes table, variants, Off / hidden entries |
| [ui/shape_keys.md](ui/shape_keys.md) | Shape keys: the table, purposes (visemes, eyelids, face tracking), off / on values, value, bake | shape keys |
| [ui/toggles.md](ui/toggles.md) | Toggles page, the tree: menu as a tree, its look, file-tree edits (copy, paste, drag, undo), several picked, the grey details, the Starts column, archived toggles | the toggles tree |
| [ui/toggle_editor.md](ui/toggle_editor.md) | Toggles page, a picked entry: label from its action, guessed toggles and sliders, delete and keys, platform boxes and aligned labels, cyclers, takeovers, "Add toggle" from a mesh or key, the toggle preview, menu colour formats | a toggle's, cycler's or takeover's settings |
| [ui/bones.md](ui/bones.md) | Bones (PhysBones): chains, colliders, default system per target and overrides, curves and the curve editor, per bone settings, Del and right-click menu; in-game values, Take and Send (task 132) | the Bones page's editors |
| [ui/previews.md](ui/previews.md) | the 3D previews in general: material preview, mesh preview, Wireframe / Solid / Texture, Off meshes left out, the preview camera | any 3D preview, the shared view |
| [ui/bones_preview.md](ui/bones_preview.md) | the Bones preview: bones and colliders per platform, weight paint, Resonite's chain simulated, dances and clips, bone dots, collider gizmos | the Bones preview |
| [ui/textures.md](ui/textures.md) | Textures: thumbnails and the lightbox, match text, size / format, right-click assignment, unused files | the Textures page, thumbnails |
| [ui/resonite_pages.md](ui/resonite_pages.md) | Avatar setup > Resonite: its pages in the setup list, Avatar (protection, blink keys, first person, materials, context menu), Avatar Standards, custom spaces, placing a new slot, the slot picker | Resonite's pages |
| [ui/in_world.md](ui/in_world.md) | the In-world avatar page (live link): connect, avatar list, picked avatar's read, comparison (count lines; the rows, Take and Send on the module pages since task 132) | the live link's UI ([resonite_link.md](resonite_link.md) for the link itself) |
| [ui/statistics_build.md](ui/statistics_build.md) | Statistics (variant boxes, results, dependencies) and the Build tab | Statistics, Build |
| [ui/messages.md](ui/messages.md) | the messages drawer: rows, copy, filters | messages, warnings shown |
| [ui/settings.md](ui/settings.md) | Settings: Substance Painter dialog and settings, updates | Settings, the updater's UI, Painter's dialog |
