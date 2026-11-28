
# user ui
## language
- every visible string comes from a translation file (Fluent `.ftl`, `locales/<lang>/`), never a literal in code; this includes warnings, errors and the names of derived things the app explains
- the language can be switched in the settings without restarting; English is the only language for now and the fallback for missing strings
- layouts must allow longer text (other languages can be 30-50% longer) and non-Latin scripts (CJK fonts)
## user input section
- .blend or model extension file : required
    - depending on which we get we can derive more and do more.
- textures : optional
    - .spp files, texture files or directories are accepted
- unity project folder : optional
    - used to reuse existing GUIDs and settings; without it nothing is derived from unity
## config
- show the config that the user can edit
- the meshes picked for export, with a checkbox per mesh to exclude it
- texture output: unity max size (default 2048), per texture or for all
- per slider: the step size used for the resonite cycling value (default 0.1 over 0-1, see mapping.md)
## dependencies
- show which versions the unitypackage is built against (Poiyomi Toon free, VRCFury, VRChat Avatars SDK) and where to get them
- if a unity project was given and its installed versions differ, show a warning
## result 
- show the user the derived data, also the results of their config, whats expected in unity(hierarchy, toggles,physbones,material assignments,texture assignments), and whats expected in resonite mostly the platform specific things
    - for meshes show vertex/face information and compare it to the original
    - unity version shows Avatar Performance Ranking estimation based on VRChat documentation
    - importance depends on wether its relevant for the user to see if the app detected everything properly, and also to see if the users input effected the generation template and derivation properly.
