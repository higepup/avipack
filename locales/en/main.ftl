# English, the fallback language: every key used in code must exist here.
# The app's name is never typed into a string: use the { $app } variable.

# Name of this language, shown in the language picker in its own language.
language-name = English

welcome-heading = Welcome to { $app }
settings-language = Language

## projects
projects-no-storage = The app folders could not be found, so projects can't be saved.
project-default-name = New avatar
project-close = Close project

## targets (the platforms a project is built for)
targets-heading = Make for
targets-hint = Untick a platform you don't use: nothing is made for it, and its inputs, settings and messages are hidden.
targets-last-one = At least one platform stays on.
platform-unity = VRChat
platform-resonite = Resonite

## inputs
inputs-drop-hint = Pick files with the buttons, or drop files and folders anywhere on this window. Your files are only read, never changed.
inputs-model = Model
inputs-required = required
inputs-optional = optional
inputs-model-missing = No model yet: add a .blend, FBX, glTF or GLB file.
inputs-pick-model = Choose model file…
inputs-textures = Textures
inputs-textures-hint = Substance Painter projects (.spp), texture images, or folders with textures.
inputs-pick-texture-files = Add files…
inputs-pick-texture-folder = Add folder…
inputs-unity = Unity project
inputs-unity-hint = Reuses the project's existing asset IDs and settings. Nothing in it is changed.
inputs-unity-not-project = This folder has no Assets and ProjectSettings folders.
inputs-pick-unity = Choose folder…
inputs-remove = Remove
inputs-missing = missing
inputs-missing-hint = This file or folder can no longer be found.
inputs-error-no-project = Create or open a project first, then add files.
inputs-error-unsupported = These files can't be used: { $files }
inputs-error-already-added = This file is already one of the project's models: { $file }
inputs-error-unity-off = A Unity project is only used for VRChat, which is turned off for this project: { $files }
drop-files-here = Drop files to add them as inputs
filter-models = Models
filter-textures = Textures
filter-images = Images

## derive
derive-run = Read files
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
derive-step-texture = Read texture { $file }
derive-step-unity = Reading the Unity project { $file }
derive-step-unity-unchanged = The Unity project { $file } is unchanged, keeping what was read before
derive-step-assigning = Matching textures to materials
derive-error-no-blender = Blender was not found. Install Blender 5, or choose blender in the settings.
derive-error-blender-unsupported = Blender { $version } is not supported; { $app } needs Blender 5. ({ $file })
derive-error-model = Blender could not read { $file }: { $detail }
derive-error-cache = Could not prepare the cache folder: { $detail }

## jobs and status
job-derive = Reading inputs
job-build = Building packages
job-starting = Starting…
# which file of how many the running step is at
job-count = { $n }/{ $total }
job-cancel = Cancel
job-cancelling = Cancelling…
job-cancelled = Cancelled. Nothing was changed.
job-crashed = The step stopped unexpectedly.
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
settings-updates-check = Check now
settings-updates-version = Version { $version }
settings-updates-checking = Checking for updates…
settings-updates-newest = This is the newest version.
settings-updates-found = Version { $version } is available…

## updates (doc/distribution.md, updates)
job-update-check = Checking for updates
job-update-download = Downloading the update
update-available = Update to { $version }
update-available-hint = A newer version of { $app } is available. Click to see what changed.
update-title = { $app } { $version } is available
update-current = You have version { $current }.
update-no-notes = This release has no notes.
update-release-page = Release page
update-install = Install and restart
update-install-hint = Downloads the update, checks its signature, replaces { $app } and starts it again. Your projects are already saved.
update-wait-for-step = Wait until the running step has finished.
update-later = Later
update-downloading = Downloading… { $received } of { $total } MB
update-downloading-unknown = Downloading… { $received } MB
update-installing = Installing…
update-restarting = Installed. { $app } is starting again…
update-cancelled = The update was cancelled.
update-error-no-key = Updates are not published for this build yet. Install new versions by hand.
update-error-not-found = No published releases were found. Install new versions by hand.
update-error-invalid-key = The update key built into { $app } is broken ({ $detail }). Install new versions by hand.
update-error-http = The update server answered with error { $status }. Try again later.
update-error-network = The update server could not be reached. Check your internet connection. ({ $detail })
update-error-too-large = The update server sent more data than expected. Nothing was installed.
update-error-release-data = The release list could not be read ({ $detail }).
update-error-no-asset = Version { $version } has no download for this system ({ $target }).
update-error-no-signature = { $file } has no signature, so it can't be checked. Nothing was installed.
update-error-size = { $file } did not download completely. Nothing was installed; try again.
update-error-bad-signature = The download's signature does not match. Nothing was installed. ({ $detail })
update-error-signed-name = The signature is not for { $file }. Nothing was installed.
update-error-archive = The download could not be unpacked ({ $detail }). Nothing was installed.
update-error-no-binary = { $file } does not contain { $binary }. Nothing was installed.
update-error-io = The update could not be written ({ $detail }).
update-error-restart = The update was installed, but { $app } could not start again ({ $detail }). Start it yourself.

## texture thumbnails
thumbnail-loading = Loading preview…
thumbnail-error = { $file } could not be read: { $detail }
thumbnail-preview = Preview of { $file }
# Over the source files a written texture is made from, each on its own line
thumbnail-made-from = Made from:
# The engines a written texture is for
texture-engine-unity = Unity
texture-engine-resonite = Resonite
thumbnail-size = { $width } × { $height } px
lightbox-close = Close the preview
lightbox-channels-rgba = RGBA
lightbox-channels-rgb = RGB
lightbox-channels-r = R
lightbox-channels-g = G
lightbox-channels-b = B
lightbox-channels-a = A
lightbox-no-alpha-hint = This file has no alpha channel.

## Painter
settings-painter-never = Never open Substance 3D Painter
settings-painter-never-hint =
    Painter projects (.spp) are then not read.

    Export their textures in Substance 3D Painter yourself (File > Export Textures) and add the folder as a texture input instead.
settings-painter-ask = Tell me before Substance 3D Painter opens
painter-notice-title = Substance 3D Painter will open
painter-notice = To read the textures of { $files }, { $app } now opens Substance 3D Painter in its own window. It works on a copy of { $count ->
        [one] the project
       *[other] the projects
    }, never on your file, and closes by itself when it is done. Please don't use that window meanwhile.
painter-notice-continue = Open Painter and continue
painter-notice-skip = Skip the .spp files this time
