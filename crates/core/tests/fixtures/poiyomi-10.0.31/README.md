# Poiyomi Toon 10.0.31 excerpt

`Poiyomi Toon.excerpt.shader`: lines of the shipped `Poiyomi Toon.shader` (com.poiyomi.toon 10.0.31, MIT, license
in the file's header) that the material writer (`avipack_core::unity::poiyomi`, task 018) depends on: the shader
name, the `_Mode` rendering presets with their `on_value_actions`, and the property lines it writes (with their
`ThryToggle` / `TextureKeyword` attributes). The unit tests parse it and check the shipped tables against it.

Made from the installed package of a VRChat test project with a short script (task 018); rebuild it the same way
when the built-against Poiyomi version changes. Dev test data only, not shipped.
