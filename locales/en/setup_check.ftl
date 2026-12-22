# What the setup check says without a build (task 160): actions on what the model doesn't have.
warn-toggle-mesh-missing = { $kind ->
    [slider] Slider
    [cycler] Cycler
    [takeover] Takeover
   *[toggle] Toggle
} { $toggle } acts on { $mesh }, which is not in the model, { $rest ->
    [works] so that action does nothing. Its other actions still work.
   *[none] so it does nothing.
}
warn-toggle-key-missing = { $kind ->
    [slider] Slider
    [cycler] Cycler
    [takeover] Takeover
   *[toggle] Toggle
} { $toggle } uses shape key { $key }, which { $mesh } doesn't have, { $rest ->
    [works] so that action does nothing. Its other actions still work.
   *[none] so it does nothing.
}
warn-toggle-material-missing = { $kind ->
    [slider] Slider
    [cycler] Cycler
    [takeover] Takeover
   *[toggle] Toggle
} { $toggle } swaps material slot { $slot } of { $mesh } to { $material }, but that slot or material doesn't exist, { $rest ->
    [works] so that action does nothing. Its other actions still work.
   *[none] so it does nothing.
}
# On a closed submenu, section or list with marked rows in it.
mark-inside = { $count ->
    [one] A warning is in here
   *[other] { $count } warnings are in here
}
