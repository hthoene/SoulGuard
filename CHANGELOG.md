# Changelog

## Unreleased

- `/soulguard version` shows version, build and server, also as `/worldguard version` and `/wg version`. `commands.familiar-names = false` in `plugins/soulguard/config.toml` switches these two names off.
- Regions are read from `plugins/soulguard/worlds/<world>/regions.yml`, in the format WorldGuard's users know, and saved in the background. A broken file is never written over, the last five versions are kept, and an edit by hand while the server runs is noticed.
- `/rg load` reads the regions again, `/rg save` writes them now.
- `/rg define`, `redefine`, `remove`, `addowner`, `addmember`, `removeowner`, `removemember`, `flag`, `flags`, `info`, `list`, `setpriority` and `setparent` with the aliases, switches and permissions WorldGuard's users know. A region comes from the selection in SoulEdit or, with `-b x1,y1,z1,x2,y2,z2`, from two corners. Regions do not protect anything yet.
- The colours of messages are WorldGuard's; the section `colors` in `config.toml` changes them.
- Each world can have a `config.toml` of its own with what differs there. `protection.use-max-priority-association = true` lets only the regions with the highest priority at a place say who is a member.
