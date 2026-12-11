# Agent instructions

- At intake, clarify open decisions that affect acceptance. When the task is clear, go straight to a short plan. Follow [the task workflow](docs/TASK_WORKFLOW.md) as each stage begins.
- Use the `computer-use` skill and tools only when the user explicitly requests them.
- For app code, start with the relevant section of [the architecture map](docs/ARCHITECTURE.md), then the affected code and tests. Update the map in the same PR when architecture or saved data changes.
- Keep logic and tests in Bevy-free `table-core`. `table-app` renders core results. The table window uses calibration only, in 16 px increments.
- Use Vulkan as the sole graphics backend for development, tests that render, visual checks, diagnostics and release builds on every desktop platform. Configure it explicitly in `table-app`. Keep all launch paths free of alternative backends and fallbacks. Verify renderer changes in both the GM and player windows on Vulkan.
- Before launching with a clean Windows test profile, create `%USERPROFILE%\AppData\Local` even when `LOCALAPPDATA` points elsewhere. Use [the test profile helper](tools/prepare-test-profile.ps1) to prepare the profile and obtain the game's environment. See [the launch example](docs/TASK_WORKFLOW.md#clean-windows-test-profile).
- For saved scene or campaign changes, bump the corresponding format and include a migration and frozen fixture. For art, follow the licensing and credits rules in the architecture map.
- When adding a map material or prop texture, assign it to every applicable scene-generation theme in the same change and document its role in each theme. Share textures across themes by reference and keep one source PNG per asset.
- For behavior changes, commit the failing regression test first. Use Conventional Commits and keep each task isolated from existing work.
- For every release, list what was added, changed and fixed since the previous stable tag in Russian and English. Follow the [release notes steps](docs/TASK_WORKFLOW.md#release-notes) before pushing the version tag.
