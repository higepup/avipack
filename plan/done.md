# done and dropped tasks
Moved here from [README.md](README.md) by the commit that finished (or dropped) each task. Not loaded by default.

| # | task | group | depends |
| --- | --- | --- | --- |
| 001 | [workspace, identity, i18n scaffold](001-workspace-identity-i18n.md) | foundation | - |
| 002 | [storage folders and projects](002-storage.md) | foundation | 001 |
| 003 | [config and derived data model](003-data-model.md) | foundation | 001 |
| 004 | [tool discovery and script runner](004-tool-runner.md) | foundation | 001 |
| 005 | [blender derive](005-blender-derive.md) | blender | 003, 004 |
| 006 | [blender export: normalise, modifiers, FBX](006-blender-export.md) | blender | 005 |
| 007 | [decimation and clones](007-decimation.md) | blender | 006 |
| 008 | [UV discard layer](008-uv-discard.md) | blender | 006 |
| 009 | [painter runner](009-painter-runner.md) | textures | 004 |
| 010 | [painter export](010-painter-export.md) | textures | 003, 009 |
| 011 | [texture file ingest](011-texture-ingest.md) | textures | 003 |
| 012 | [texture assignment](012-texture-assignment.md) | textures | 005, 010, 011 |
| 013 | [texture repacking per target](013-texture-repack.md) | textures | 012 |
| 014 | [default rules: shape keys, physbones](014-default-rules.md) | rules | 005 |
| 015 | [unity project reader](015-unity-project-reader.md) | rules | 003 |
| 016 | [unitypackage writer and GUIDs](016-unitypackage-writer.md) | unity | 001 |
| 017 | [unity import settings (.meta)](017-unity-meta.md) | unity | 016 |
| 018 | [poiyomi materials](018-poiyomi-materials.md) | unity | 013, 016 |
| 019 | [prefabs: descriptor, physbones, VRCFury, variants](019-unity-prefabs.md) | unity | 014, 017, 018 |
| 020 | [performance ranking estimate](020-performance-ranking.md) | unity | 005, 013 |
| 021 | [resonite reference packages](021-resonite-references.md) | resonite | - |
| 022 | [resonitepackage container and MeshX](022-resonite-container.md) | resonite | 006, 021 |
| 023 | [resonite components: materials, toggles, bones](023-resonite-components.md) | resonite | 013, 014, 022 |
| 024 | [UI shell and inputs](024-ui-shell.md) | ui | 002, 003 |
| 025 | [UI config editors](025-ui-config.md) | ui | 024, 014 |
| 026 | [UI results and warnings](026-ui-results.md) | ui | 025, 019, 023 |
| 027 | [unity 6 command-line test workflow](027-test-unity6.md) | testing | 016, 028 |
| 028 | [unity 2022.3 batchmode test workflow](028-test-unity2022.md) | testing | 016 |
| 029 | [resonite MCP test workflow](029-test-resonite.md) | testing | 022 |
| 033 | [UI feedback from the first try](033-ui-feedback.md) | ui | 024, 025, 010 |
| 034 | [platform targets and toggle exclusion](034-targets-toggle-exclusion.md) | rules | 025, 033 |
| 035 | [live toggle setup through ResoniteLink (later)](035-resonitelink-setup.md) | later | 023 |
| 036 | [unity reference files](036-unity-references.md) | testing | 015, 017, 028 |
| 037 | [UI redesign from the mockups](037-ui-redesign.md) | ui | 025, 033, 034 |
| 038 | [resonite avatar setup: root, rig, IK, proxies, body](038-resonite-avatar-setup.md) | resonite | 023, 029 |
| 040 | [resonite avatar settings in the UI](040-resonite-avatar-settings-ui.md) | ui | 038, 039 |
| 041 | [messages drawer: open rows, copy, filters](041-messages-drawer.md) | ui | 037 |
| 042 | [textures assignable by right-click](042-texture-right-click.md) | ui | 025, 037 |
| 043 | [additional models: clothing and hair from other model files](043-additional-models.md) | blender | 006, 024, 025 |
| 044 | [additional models: bone matching through a humanoid map](044-additional-bone-matching.md) | blender | 043 |
| 045 | [additional models: change the file](045-additional-model-change.md) | ui | 043 |
| 046 | [texture assignment: word matching fallback](046-texture-word-matching.md) | textures | 012 |
| 047 | [toggles: name a new toggle after its action](047-toggle-label-from-action.md) | ui | 025 |
| 048 | [first-person hide fix in VR](048-first-person-hide-fix.md) | resonite | 038 |
| 049 | [material preview: wireframe of the material's faces](049-material-preview.md) | ui | 005, 012, 037 |
| 050 | [additional models: spacing, offset, placement preview](050-additional-placement.md) | ui | 043, 049 |
| 051 | [material preview: the texture on the faces](051-material-preview-texture.md) | ui | 049 |
| 052 | [a "Read files" button wherever reading is asked for](052-read-files-buttons.md) | ui | 049, 050 |
| 053 | [material preview: the whole avatar](053-whole-avatar-preview.md) | ui | 051 |
| 054 | [inputs preview: wireframe, solid, texture](054-inputs-preview-modes.md) | ui | 050, 053 |
| 055 | [additional models: one skeleton, children follow](055-additional-armature-merge-fix.md) | blender | 043, 044 |
| 056 | [menu tree in the outputs: top menu look, submenus](056-menu-tree-output.md) | rules | 019, 023 |
| 057 | [toggles page: the menu as a tree](057-toggles-menu-hierarchy.md) | ui | 025, 047 |
| 058 | [toggles: edit and delete guessed toggles, delete button, keys in the tree](058-toggle-edit-delete.md) | ui | 057 |
| 059 | [tables: drag to paint the joined choices](059-seg-drag-paint.md) | ui | 025, 037 |
| 060 | [inputs: read single parts again](060-read-parts-again.md) | ui | 024, 043, 052 |
| 061 | [inputs: what a read changed, settings follow merge renames](061-read-changes-summary.md) | rules | 060 |
| 062 | [meshes & variants: a preview like the textures page](062-mesh-preview.md) | ui | 049, 051, 053, 054 |
| 068 | [toggles tree: icons, counts, no selection arrow](068-toggle-tree-look.md) | ui | 057, 058 |
| 069 | [toggles tree: drag and drop, right-click menu, copy / paste / duplicate, undo](069-toggle-tree-edits.md) | ui | 068 |
| 070 | [menu colour: HEX, RGB and HSV input](070-colour-formats.md) | ui | 057 |
| 071 | [model collections: pick which ones are read](071-model-collections.md) | blender | 005, 043, 060 |
| 072 | [meshes that are Off hide their setup, keep it](072-off-meshes-hide-setup.md) | ui | 025, 034, 043, 057 |
| 073 | [hidden-entries note, unused files dropdown, no stale materials](073-hidden-note-unused-files.md) | ui | 072 |
| 074 | [texture 2D preview: lightbox on click, preview on hover](074-texture-preview.md) | ui | 051 |
| 075 | [shape keys: a default value](075-shape-key-default-value.md) | rules | 014, 023 |
| 076 | [PhysBones: one Resonite dynamic bone chain per child](076-resonite-multi-chain.md) | resonite | 023, 034 |
| 077 | [PhysBones: Del deletes the selected chain, right-click menu](077-physbones-delete-menu.md) | ui | 025, 069 |
| 078 | [cyclers: one menu item that steps through sets of actions](078-cyclers.md) | rules | 023, 057, 075 |
| 079 | [decimated preview, original triangles shown](079-decimated-preview.md) | ui | 007, 062 |
| 080 | [textures: a size and format per used texture, or for all](080-texture-size-format.md) | textures | 013, 017, 020, 023, 037 |
| 081 | [PhysBones preview: bones and colliders per platform](081-physbone-preview.md) | ui | 023, 062, 076 |
| 082 | [meshes: Hidden, in the avatar but starting off](082-mesh-hidden.md) | ui | 025, 034, 078 |
| 083 | [meshes: On / Off, then Full / Decimated and Visible / Hidden](083-mesh-row-switches.md) | ui | 079, 082 |
| 084 | [fuzzy search in the search fields](084-fuzzy-search.md) | ui | 025 |
| 085 | [the project file: keep it in your own folder, open one sent](085-project-file.md) | rules | 002, 024 |
| 086 | [shape keys: bake a key into the mesh at its value](086-shape-key-bake.md) | blender | 006, 075 |
| 087 | [resonite avatar standard: dynamic variables, material drivers, a tab of its own](087-resonite-avatar-standard.md) | resonite | 023, 038, 040 |
| 088 | [avatar standard page: every variable, set up or a field to set it up](088-standard-page-all-variables.md) | resonite | 087, 091 |
| 089 | [custom variable spaces: the user's own spaces and variables](089-custom-variable-spaces.md) | resonite | 087, 091 |
| 090 | [extensions page: read the variables a system uses](090-extensions-read-system.md) | resonite | 089 |
| 091 | [Resonite's pages as setup list entries, no tab row](091-resonite-pages-in-setup-list.md) | ui | 087 |
| 093 | [avatar standard: fixed names, a slot per box](093-standard-fixed-names-placement.md) | resonite | 088, 089 |
| 094 | [avatar standard: set variables up in the Target column, place custom slots in a preview](094-standard-target-setup.md) | resonite | 093 |
| 095 | [meshes and shape keys: "Add toggle" in the right-click menu](095-add-toggle-from-menu.md) | ui | 058, 069, 077, 082 |
| 096 | [meshes: a toggle icon that opens the mesh's toggle](096-mesh-toggle-icon.md) | ui | 057, 095 |
| 097 | [toggles tree: icons for what a toggle changes](097-toggle-kind-icons.md) | ui | 068, 078 |
| 098 | [tables: sort by a click on a column's header](098-sortable-tables.md) | ui | 025, 080 |
| 099 | [toggles tree: what a toggle changes as grey details](099-toggle-row-details.md) | ui | 097 |
| 100 | [the side list is resizable](100-resizable-side-list.md) | ui | 025, 037 |
| 101 | [toggles tree: pick several entries, move them together](101-toggles-multi-select.md) | ui | 069 |
| 102 | [toggles tree: the details in one column, icon first](102-toggle-details-column.md) | ui | 099, 100 |
| 103 | [toggles: a preview of what the toggle changes](103-toggle-preview.md) | ui | 049, 062, 102 |
| 104 | [textures: single-colour maps are used as their colour](104-flat-textures.md) | textures | 011, 012, 013, 080 |
| 105 | [the side list's width per project and page](105-list-width-per-project.md) | ui | 100 |
| 106 | [toggles tree: each toggle's Starts on its row, the preview fills the panel](106-toggle-starts-in-tree.md) | ui | 059, 102, 103 |
| 107 | [toggles: archive those on what the model no longer has](107-archive-missing-toggles.md) | ui | 072, 073 |
| 108 | [avatar standard: a new slot by default, short labels](108-standard-new-slot-default.md) | resonite | 093, 094 |
| 109 | [custom spaces: pick where the variables go](109-custom-space-placement.md) | resonite | 089, 108 |
| 110 | [Bones: a default system per target, overrides, granular PhysBones](110-bones-default-system-override.md) | ui | 023, 076, 081 |
| 111 | [toggle preview: the key mesh whole; start checkboxes under "Default"](111-key-preview-whole-starts-checkbox.md) | ui | 103, 106 |
| 112 | [the Validation tab is Statistics](112-statistics-tab.md) | ui | 020, 026 |
| 113 | [PhysBone curves and Resonite's per-bone settings](113-physbone-curves.md) | ui | 110 |
| 114 | [Bones preview: the weight paint by depth](114-weight-paint-depth.md) | ui | 081, 113 |
| 115 | [Bones preview: Resonite's chain simulated](115-resonite-swing-preview.md) | ui | 110, 113, 114 |
| 116 | [PhysBone curves: Unity's key and tangent controls](116-unity-curve-controls.md) | ui | 113 |
| 117 | [Bones preview: dances, the whole model, bone dots](117-bones-preview-dances.md) | ui | 114, 115 |
| 118 | [previews: the camera turns around what is focused, smoother zoom and pan](118-preview-camera.md) | ui | 049, 117 |
| 119 | [Bones preview: collider gizmos, colliders in #00c7ff](119-collider-gizmos.md) | ui | 081, 117, 118 |
| 120 | [Bones preview: motion-capture dance clips](120-dance-clips.md) | ui | 117 |
| 121 | [ResoniteLink: connect to Resonite](121-resonitelink-connection.md) | link | 023 |
| 122 | [ResoniteLink: pick an avatar in the world](122-resonitelink-avatar-picker.md) | link | 121 |
| 123 | [ResoniteLink: read the picked avatar, refresh](123-resonitelink-read-avatar.md) | link | 122 |
| 124 | [ResoniteLink: compare the avatar with the project](124-resonitelink-compare.md) | link | 123 |
| 125 | [projects in a folder next to the model, or a folder you pick](125-project-folder.md) | rules | 085 |
| 126 | [ResoniteLink: sync dynamic bones (the first sync module)](126-resonitelink-dynamic-bones.md) | link | 124 |
| 127 | [one slot picker for new slots and targets: colour, slot, path below](127-slot-picker.md) | ui | 094, 109 |
| 128 | [takeovers: a toggle that takes over others while it is on](128-takeovers.md) | rules | 078, 057, 097 |
| 129 | [textures: smart compression, the format shown and changeable](129-smart-compression.md) | textures | 080, 104, 020 |
| 130 | [docs: smaller pieces so agents read only what a task needs](130-lean-docs.md) | docs | 126, 128 |
| 131 | [docs: config.md split by area](131-config-split.md) | docs | 130, 129 |
| 132 | [ResoniteLink: sync on each module's page, in-game values next to the app's](132-sync-on-module-pages.md) | link | 126, 110 |
| 133 | [tests: fewer, merged, only what can break; planned test runs](133-test-cleanup.md) | testing | 132 |
| 134 | [ResoniteLink: compare from the read data, no Blender export](134-compare-without-export.md) | link | 124, 132 |
| 135 | [ResoniteLink: find things after renames, a match score per module](135-fuzzy-matching.md) | link | 124, 126, 132, 134 |
| 136 | [ResoniteLink: refresh the synced fields a page shows when it shows them](136-refresh-on-view.md) | link | 132, 135 |
| 137 | [UI layout pass: previews on the right, margins](137-ui-layout-pass.md) | ui | 037, 100, 103, 128, 129, 136 |
| 138 | [the top bar is the window's title bar](138-title-bar.md) | ui | 037 |
| 139 | [lists moved with the arrow keys, tidier texture tables](139-list-keys-texture-tables.md) | ui | 069, 080, 101 |
| 140 | [toggle editor: order and delete buttons first, aligned labels, no empty boxes](140-toggle-editor-tidy.md) | ui | 078, 128, 137, 139 |
| 141 | [Resonite's Avatar page: first person, materials and menu as sections](141-resonite-avatar-page.md) | ui | 040, 091, 121, 137 |
| 142 | [the setup list collapses to icons, title bar and tab bar the same size](142-collapsible-sidebar.md) | ui | 137, 138 |
| 143 | [Avatar Standards as nested sections with checkboxes](143-standards-sections.md) | ui | 088, 089, 094 |
| 144 | [Resonite's named colours in every colour picker](144-named-colours.md) | ui | 070, 094, 127 |
| 145 | [slot picker: always colour, slot and name, a warning for the bare avatar root](145-slot-picker-rework.md) | ui | 127, 144 |
| 146 | [readable hints: paragraphs and lists](146-readable-hints.md) | ui | 037 |
| 147 | [Resonite's Assets page: slots for materials, textures, proxies and toggle logic](147-resonite-assets-page.md) | resonite | 145 |
| 148 | [a toggle in several exclusive groups](148-several-exclusive-groups.md) | toggles | 147, 150 |
| 149 | [texture preview: RGBA, RGB and single channels](149-preview-channels.md) | ui | 074 |
| 150 | [the Toggles list behaves like the real toggles](150-toggle-simulation.md) | ui | 103, 106, 128 |
| 151 | [smaller previews, dragged wider or narrower per page](151-preview-width.md) | ui | 137, 142 |
| 152 | [perspective view in the 3D previews, with a switch to orthographic](152-perspective.md) | ui | 118, 119, 094 |
| 153 | [curve editor: a double-click changes the tangent type](153-curve-double-click.md) | ui | 116, 146 |
| 154 | [long lists stay smooth](154-long-lists.md) | ui | 089, 098, 147 |
| 155 | [the setup list is dragged wider, narrower or down to its icons](155-draggable-sidebar.md) | ui | 142, 151 |
| 156 | [texture previews show the processed files the engines get](156-processed-previews.md) | ui | 013, 074, 080, 149 |
| 157 | ["Add to" is always a new slot](157-add-to-new-slot.md) | ui | 109, 127, 145 |
| 158 | [first person: one checkbox per mesh](158-first-person-checkbox.md) | resonite | 040, 048, 141, 154 |
| 159 | [Toggles page: no name above the Label field, column headings in the top menu's row](159-toggles-names-headings.md) | ui | 058, 068, 148, 150 |
| 160 | [warnings counted by the badges are marked and found with a click](160-find-warnings.md) | ui | 107, 154 |
| 161 | [a project folder or output next to a Unity project's Assets](161-beside-unity-assets.md) | rules | 125 |
| 162 | [app icon](162-app-icon.md) | distribution | 001, 031 |
| 163 | [shorter rows on the Inputs tab](163-inputs-texts.md) | ui | 037, 043, 044 |
| 164 | [scrolling with the middle mouse button](164-middle-mouse-scrolling.md) | ui | 037, 154 |
| 165 | [the 3D previews show the model's own shading](165-preview-shading.md) | ui | 051, 054, 079, 152 |
| 166 | [toggles for shape keys named hide or show](166-hide-show-shape-keys.md) | rules | 014 |
| 167 | [colliders compared, taken and sent over the live link](167-collider-sync.md) | resonite | 126, 132, 135, 136 |
| 168 | [free order in the toggles' menu](168-free-menu-order.md) | ui | 057, 069, 101 |
| 169 | [adding an exclusive group with a button](169-add-group-field.md) | ui | 148 |
