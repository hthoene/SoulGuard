# Changelog

## Unreleased

- `/soulguard version` shows version, build and server, also as `/worldguard version` and `/wg version`. `commands.familiar-names = false` in `plugins/soulguard/config.toml` switches these two names off.
- Regions are read from `plugins/soulguard/worlds/<world>/regions.yml`, in the format WorldGuard's users know, and saved in the background. A broken file is never written over, the last five versions are kept, and an edit by hand while the server runs is noticed.
- `/rg load` reads the regions again, `/rg save` writes them now.
- Each world can have a `config.toml` of its own with what differs there. `protection.use-max-priority-association = true` lets only the regions with the highest priority at a place say who is a member.
