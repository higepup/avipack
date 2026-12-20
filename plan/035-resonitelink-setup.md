# 035 live toggle setup through ResoniteLink (later)
status: dropped
depends: 023

## decision
Superseded 2026-12-20: the live link is planned again in a new form (no avatar id, the user picks an in-world avatar, read and compare first, sync module by module, its own crate): [doc/resonite_link.md](../doc/resonite_link.md), tasks 121-124.

Dropped 2026-11-30: not built. The package already delivers the same toggles, sliders and dynamic bones; ResoniteLink is an unauthenticated beta protocol that needs the user to host as Builder and switch it on each session. The research below is kept in case this is reconsidered.

## goal
An optional, separate mode that sets up toggles, sliders and dynamic bones on an avatar that is already in the user's Resonite world, through ResoniteLink, instead of a package.

## scope
- in: first decide whether this is allowed: it is the app's first live connection, which the spec rules out today (doc/specification.md, "Not used"); check whether ResoniteLink is on in every Resonite install or needs a setting (a conflict with "no user setup"); then: picking the avatar, building only on it and changing nothing else, the same rules as the package (doc/mapping.md)
- out: anything before the package path (022, 023) works

## done when
- decided and documented; if built: toggles set up live on a test avatar match what the package would contain, and nothing outside the avatar changed

## spec
- doc/specification.md
- doc/mapping.md

## decision research (2026-11-30)
Research only; nothing built, the spec is unchanged. Whether to allow the mode is the user's call (it changes
doc/specification.md, "Not used").

### facts
- **ships with Resonite, off by default.** ResoniteLink is part of the client (the record's `FeatureFlags` already
  list `RESONITE_LINK`; protocol library 0.13.1.0 in 2026.11.26.1331, doc/mapping.md). It came in Beta 2026.1.8.6,
  whose notes say it "needs to be enabled first. Only host can do this." In the graphical client: Dash > Session >
  Settings > "Enable ResoniteLink", which then shows `ResoniteLink running on port: <port>` (ResoniteLink repo,
  `docs/docs/setup.md`). Nothing says the switch is remembered: it belongs to the running session, so the user clicks
  it again in every session. No mod, plugin or config file is needed
- **who may enable it**: only the session host, and only when the host is Builder or Admin (Beta 2026.1.9.1218 added
  `ResoniteLinkPermissions`; existing worlds were upgraded to allow it only for a Builder/Admin host). A world can
  turn it off or make it read-only (`ResoniteLinkPermissions`: `AllowReadAccess`, `AllowWriteAccess`, editable only
  by the world's creator while hosting). Non-host use is an open request (issue #41). So the user must host the
  world the avatar is in (their home works; a friend's session does not)
- **port and discovery**: random port by default (headless: `forceResoniteLinkPort`, `enableResoniteLink <port>`,
  0 = random). The library has `LinkSessionListener`: Resonite announces sessions as JSON over UDP on port 12512
  every 10 s (`sessionName`, `sessionID`, `linkPort`), so an app can find the port without the user typing it
  (not yet checked against a desktop client). Connecting works on `localhost`; the announced LAN address is refused
  (issue #132), so in practice it listens on loopback only
- **no authentication.** Any local process, including Resonite's own in-world WebSocket component connecting to
  localhost, can read and write the whole world while it is on (Frooxius on issue #92; a key is requested in issue
  #94, open). Objects under a `SimpleAvatarProtection` the connecting user does not own are excluded (Beta
  2026.1.8.6), so the user's own avatar is reachable, a foreign protected one is not
- **beta**: the maintainers keep it open to significant breaking changes (README, docs index); open bugs include
  importMeshJSON with UVs (#153), too large responses (#69), the first request failing (#64)
- **what the protocol does** (JSON over WebSocket): `getSlot` (with depth, optional component data), `addSlot`,
  `updateSlot`, `removeSlot`, `getComponent`, `addComponent`, `updateComponent`, `removeComponent`, references as
  `{"$type":"reference","targetId":...}`, every value typed (`{"$type":"float3","value":...}`),
  `dataModelOperationBatch` (operations run in order with no engine update in between), asset imports (texture,
  mesh raw/JSON, audio, cubemap; reading assets is not planned), reflection (`getComponentDefinition` etc.),
  `callSyncMethod`, `requestSessionData` (Resonite and ResoniteLink versions, a unique session ID). IDs are strings,
  client-chosen or `Reso_...`, not persistent across save/load. There is no "who am I / my avatar" query and no
  undo integration; changes made through it are plain world changes
- **done by hand already**: the dev tooling (`resolink-mcp`, `src/scripts/setup-dergal-features.ts`) built toggles
  on an avatar in the world, and the 021/023/038 references were built and read live (doc/resonite_package.md,
  doc/resonite_avatar.md)

### against "no user setup"
Not a setting in the sense of the rule (no mod, plugin, add-on or file to configure; it is in every install), but
it is a per-session action with conditions the app cannot fix: host the world, be Builder/Admin, the world must
allow it, click "Enable ResoniteLink" each time. That is about as much work as dragging a package in, but it fails
in ways a package never does (not the host, world forbids it, port not announced).

### reuse of the package writer
- **reusable as is**: `toggles::resolve` (menu items, start states, exclusive groups, left-out warnings) takes a
  `Meshes` trait, so a scanned in-world avatar can stand in for `Built`; `bones::ChainValues` (PhysBone ->
  `DynamicBoneChain` numbers); the rules in mapping.md (toggles, sliders, menus, dynamic bones)
- **reusable with a second backend**: `record::Tree` / `ComponentBuilder` already model slots, components and members
  with IDs; `toggles::add` and `bones::add` emit into it. A live backend would walk the same tree and send
  `addSlot` / `addComponent` / `updateComponent` instead of BSON. Two gaps: the tree's `bson::Value` has no Resonite
  type (`float3` vs `float4`, `colorX`), which ResoniteLink needs on every value (keep the type next to the value,
  or ask `getComponentDefinition` once per type), and member IDs are Resonite's, not ours (add the components, read
  them back, then send the references in a second pass)
- **new**: everything that points at the avatar. The package writer owns the whole hierarchy (`Model` > armature >
  one slot per mesh); live, the meshes, bones and renderers are whatever the user's import made (Resonite's own
  importer names and nests slots differently), so mesh, bone and material slots must be matched by name to the
  config, with a report of what did not match. Shape keys: `DynamicBlendShapeDriver` matches by name, but the
  renderer's `BlendShapeWeights` hold no names and ResoniteLink cannot read mesh assets, so names come only from the
  config's model (check whether the driver binds itself when only `Renderer` and the names are set). Also new: a
  WebSocket client in Rust (e.g. `tungstenite`), discovery, the avatar picker, removing a previous run
- **not needed**: MeshX, textures, materials, the avatar setup (038/039): the avatar is already in the world and set up

### recommendation
**Not now; keep the spec as it is.** Revisit only when the user wants it, after 038-040 ship. Reasons: it adds the
app's first live connection, to an unauthenticated beta protocol that may break with any Resonite release (the app
would need per-version checks like the package, twice); it only works when the user hosts and is Builder; matching
against an avatar the app did not build is a new problem, larger than the writer; and the package already delivers
the same toggles, sliders and bones. The case for it: users whose avatar is already set up in Resonite (dressed, own
materials, own ProtoFlux) who only want the VRChat toggles and bones on it, without importing again.

If the user allows it, the minimal design:
1. a separate "set up in Resonite" action, Resonite target only, outside the generation step; the package path
   unchanged
2. the user enables ResoniteLink in a session they host; the app listens on UDP 12512 and lists announced sessions
   (fallback: type the port), connects to `ws://localhost:<port>` only, checks `requestSessionData` versions against
   the ones the app was tested with (warns on others)
3. avatar picker: read the root's children a few levels deep (no `depth: -1` on `Root`, responses can be too large),
   list slots with a `SkinnedMeshRenderer` below them (a worn avatar sits under the user's slot), the user picks one;
   from then on the app reads only that subtree
4. match the config's meshes, bones and materials to slots by name; show matched / unmatched before writing
5. plan every operation first, with a guard: each target ID (parent of an `addSlot`, slot of an `addComponent`,
   component of an `updateComponent`, every reference) must be in the picked subtree or made by the app in this run;
   anything else aborts before sending. New slots go under one `Avipack setup` slot on the avatar root; components
   that must sit on existing slots (dynamic bone chains on bones, the blend shape driver next to the renderer) are
   recorded on that slot so a later run removes them first. Writes go in `dataModelOperationBatch`es so the avatar
   never shows half a toggle
6. the user saves the avatar themselves; the app never saves, equips or otherwise touches the world
7. done-when as in the task: the live result matches the package's toggles, and a dump of the world outside the
   avatar is identical before and after

Spec change it would need (doc/specification.md): in "Not used", replace "live connections to Unity or Resonite (a
later, optional ResoniteLink tool is task 035)" with "live connections to Unity; to Resonite only the optional
ResoniteLink setup (task 035), which the user starts in a session they host with ResoniteLink enabled, and which
changes only the avatar they pick"; in "rules", add to the Resonite line "the optional ResoniteLink setup (task 035)
is the one exception to 'never connected to'".

Sources: wiki.resonite.com/ResoniteLink, /Beta_2026.1.8.6, /Beta_2026.1.9.1218, /Component:ResoniteLinkPermissions,
/Headless_Client/Configuration_File; github.com/Yellow-Dog-Man/ResoniteLink (README, `docs/docs/setup.md`,
`docs/docs/websocket/slots.md`, `ResoniteLink/LinkSessionListener.cs`, `Models/Responses/SessionData.cs`,
`Models/Messages/DataModelOperationBatch.cs`, issues #41, #64, #69, #92, #94, #132, #153).
