# 048 first-person head hide in VR
status: done
depends: 038

## goal
Hide the wearer's head in first person in VR too. The head's `RenderTransformOverride` (scale override 0 on the
meshes that move with the head) had its `Enabled` driven by `AvatarUserViewHeadOverride._overrideEnabled`, which
Resonite sets to false whenever the user is in VR, so the head showed there (user report: unlinking the drive fixes
it).

## scope
- in: the Resonite writer leaves `_overrideEnabled` empty and writes the `RenderTransformOverride` enabled; the
  `AvatarUserViewHeadOverride` stays for its position / rotation drives (the creator's desktop view behaviour)
- in: why this is safe for other users and why the head override stays, from the installed `FrooxEngine.dll`
  (`AvatarUserViewHeadOverride`, `RenderContextOverride.IsRenderable`), in doc/resonite_avatar.md
- in: the writer test asserts the override is enabled and nothing refers to its `Enabled`
- out: a separate hiding override, user settings (the per-mesh Auto / Hide / Show of task 040 is unchanged), the
  in-VR check itself (done by the user)

## done when
- `setup_matches_the_creators` (`crates/core/tests/resonite_avatar.rs`) checks: ours enabled, `_overrideEnabled`
  empty, no component refers to the `Enabled` field; the creator's still disabled and driven
- doc/resonite_avatar.md (first person in VR) and doc/testing/resonite.md updated
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace -j 2`
- by hand, by the user: worn in VR the head is hidden in first person, on desktop too, and others see the head

## spec
- [resonite_avatar.md, what the package gets](../doc/resonite_avatar.md)
- [testing/resonite.md](../doc/testing/resonite.md)
