# English, the fallback language: every key used in code must exist here.
# The app's name is never typed into a string: use the { $app } variable.

# Name of this language, shown in the language picker in its own language.
language-name = English

welcome-heading = Welcome to { $app }
welcome-body = { $app } builds VRChat and Resonite avatar packages from your model and textures.
settings-language = Language
welcome-start = Create a project on the left, or open one from the list.

## projects
projects-heading = Projects
projects-empty = No projects yet.
projects-no-storage = The app folders could not be found, so projects can't be saved.
project-new-name = New project
project-default-name = New avatar
project-create = Create project
project-close = Close project
project-none-open = No project open

## targets (the platforms a project is built for)
targets-heading = Make the avatar for:
targets-hint = Untick a platform you don't use: nothing is made for it, and its inputs, settings and messages are hidden.
targets-last-one = At least one platform stays on.
platform-unity = VRChat (Unity)
platform-resonite = Resonite

## inputs
inputs-heading = Inputs
inputs-drop-hint = Pick files with the buttons, or drop files and folders anywhere on this window.
inputs-model = Model
inputs-required = (required)
inputs-optional = (optional)
inputs-model-missing = No model yet: add a .blend, FBX, glTF or GLB file.
inputs-pick-model = Choose model file…
inputs-textures = Textures
inputs-textures-hint = Substance Painter projects (.spp), texture images, or folders with textures.
inputs-pick-texture-files = Add texture files…
inputs-pick-texture-folder = Add texture folder…
inputs-unity = Unity project
inputs-unity-hint = Reuses the project's existing asset IDs and settings. Nothing in it is changed.
inputs-unity-not-project = This folder has no Assets and ProjectSettings folders.
inputs-pick-unity = Choose Unity project folder…
inputs-remove = Remove
inputs-missing = missing
inputs-missing-hint = This file or folder can no longer be found.
inputs-error-no-project = Create or open a project first, then add files.
inputs-error-unsupported = These files can't be used: { $files }
inputs-error-unity-off = A Unity project is only used for VRChat, which is turned off for this project: { $files }
drop-files-here = Drop files to add them as inputs
filter-models = Models
filter-textures = Textures

## derive
derive-run = Read inputs
derive-needs-model = Add a model file first.
derive-outdated = The inputs changed since they were last read.
derive-done = Inputs read: { $count ->
    [one] 1 message
   *[other] { $count } messages
}.
derive-step-hashing = Checking { $file }
derive-step-model = Reading { $file }
derive-error-no-model = A model file is required.
derive-error-input = Could not read { $file }: { $detail }
derive-step-finding-blender = Looking for Blender
derive-step-model-unchanged = { $file } is unchanged, keeping what was read before
derive-step-finding-painter = Looking for Substance 3D Painter
derive-step-painter = Exporting the textures of { $file } in Substance 3D Painter
derive-step-textures = Reading textures
derive-step-unity = Reading the Unity project { $file }
derive-step-unity-unchanged = The Unity project { $file } is unchanged, keeping what was read before
derive-step-assigning = Matching textures to materials
derive-error-no-blender = Blender was not found. Install Blender 5, or choose blender in the settings.
derive-error-blender-unsupported = Blender { $version } is not supported; { $app } needs Blender 5. ({ $file })
derive-error-model = Blender could not read { $file }: { $detail }
derive-error-cache = Could not prepare the cache folder: { $detail }

## jobs and status
job-derive = Reading inputs
job-starting = Starting…
job-cancel = Cancel
job-cancelling = Cancelling…
job-cancelled = Cancelled. Nothing was changed.
job-crashed = The step stopped unexpectedly.
status-ready = Ready
status-dismiss = Dismiss
error-storage = Could not save or read the app's files: { $detail }

## warnings
warnings-heading = Messages
warnings-not-derived = Read the inputs to see what { $app } found.
warnings-none = Nothing to report.
severity-info = Info
severity-warning = Warning
severity-error = Error
subject-mesh = Mesh: { $name }
subject-material = Material: { $name }
subject-shape-key = Shape key: { $mesh } / { $name }
subject-bone = Bone: { $name }
subject-texture-set = Texture set: { $name }
subject-texture = Texture: { $name }

# Derive step notices (avipack_core::derive).
warn-no-unity-project = No Unity project given: default asset IDs are used.
warn-unity-project-unreadable = The Unity project { $file } could not be read: { $detail }

## settings
settings-open = Settings
settings-heading = Settings
settings-not-saved = The app folders could not be found: settings are not saved.
settings-blender = Blender
settings-painter = Substance 3D Painter
settings-tool-auto = Found automatically
settings-tool-browse = Choose…
settings-tool-reset = Use automatic
settings-tool-not-found = file not found
settings-tools-hint = Only set a program path if { $app } doesn't find the program by itself.
settings-updates = Updates
settings-updates-on-start = Check for updates on start

## texture thumbnails
thumbnail-loading = Loading preview…
thumbnail-error = { $file } could not be read: { $detail }

## Painter
settings-painter-never = Never open Substance 3D Painter
settings-painter-never-hint = .spp files are then not read. Export their textures in Substance 3D Painter yourself (File > Export Textures) and add the folder as a texture input instead.
settings-painter-ask = Tell me before Substance 3D Painter opens
painter-notice-title = Substance 3D Painter will open
painter-notice = To read the textures of { $files }, { $app } now opens Substance 3D Painter in its own window. It works on a copy of { $count ->
        [one] the project
       *[other] the projects
    }, never on your file, and closes by itself when it is done. Please don't use that window meanwhile.
painter-notice-continue = Open Painter and continue
painter-notice-skip = Skip the .spp files this time
