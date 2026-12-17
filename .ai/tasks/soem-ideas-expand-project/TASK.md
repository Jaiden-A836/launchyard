# SOem ideas to expand this project

<!-- Rendered from task.json. Change it with `dotfiles ai task`, not by editing this file. -->

Status: active · started 2026-12-17 08:16 · updated 2026-12-17 11:43

## Goal

SOem ideas to expand this project:
1. dev tools speicfc to dev unopitmized builds; doesnt create the gh repo (unless it's a test throwaway repo that can be discarded very easily or automatically), names the porject with 'test<number>' or something else, it is stirctly to see if the tool is owrking correctly
2. CLI/TUI commands and systems for easily commericlaizing prootypes or things that arent: converting TUI/CLI to GUI, or maybe even docs, etc
3. Types of software it needs to be able to *at leaast* build and produce relaiably: games (Arcade-like games), tools (general purpose small helper tools/utilities), workflows/things that help with work (this is different from tools and a bit more dynamic), etc you can add more but dont add *too much* and make sure they are relaitively simple but still a bare minmum of decent

What im expecting for gnerally of these producable genere's/types of projects for when generated:
1. Docs are generated
2. only GUI is present (can vary slightly on the project, which is ok)
3. Dummy proofing: can user's/beginners use it easily(this mgiht vary, if the tool or something is for experts sepeicfailly, then you can assume a bit more)?
4. Name is different eveyr gen (so gen systems must be dynamic)
5. What you do: acutally create these projects by hand (sort of), you bascially pre-write all the code, then you make the algoriths. What the algorithm does(general idea): it takes the modular compoentants and ranodmly creates the product bassed on it's algo etc (thsi is key)
6. Systems track what is already created, so that it cannot reproduce the exact same thing, pelase add fallback and enhanced systems to ensure this
Added (for video games): I would prefer if they have acutal audio, so it will need to be able to synthesize audio via code.. I also think these games need to be strictly GUI, unless a specifc speicalized game is CLI or TUI.

To do last: please provide 3 test/throwaaawy proejcts(without remote repo) that I can test out and see. then I can provide much better feedback. anotehr hting: add to '.ai/tmp' with pcitures of seveeral throway test gen proejcts so I can see how they look etc

## Steps

1. [ ] Dev tools speicfc to dev unopitmized builds; doesnt create the gh repo (unless it's a test throwaway repo that can be discarded very easily or automatically), names the porject with 'test<number>' or · draft
2. [ ] CLI/TUI commands and systems for easily commericlaizing prootypes or things that arent: converting TUI/CLI to GUI, or maybe even docs, etc · draft
3. [ ] Types of software it needs to be able to *at leaast* build and produce relaiably: games (Arcade-like games), tools (general purpose small helper tools/utilities), workflows/things that help with work · draft
4. [ ] Docs are generated · draft
5. [ ] Only GUI is present (can vary slightly on the project, which is ok) · draft
6. [ ] Dummy proofing: can user's/beginners use it easily(this mgiht vary, if the tool or something is for experts sepeicfailly, then you can assume a bit more)? · draft
7. [ ] Name is different eveyr gen (so gen systems must be dynamic) · draft
8. [ ] What you do: acutally create these projects by hand (sort of), you bascially pre-write all the code, then you make the algoriths. What the algorithm does(general idea): it takes the modular compoentan · draft
9. [ ] Systems track what is already created, so that it cannot reproduce the exact same thing, pelase add fallback and enhanced systems to ensure this · draft

## Handoff

- Done: 0 of 9 steps.
- Next: step 1, Dev tools speicfc to dev unopitmized builds; doesnt create the gh repo (unless it's a test throwaway repo that can be discarded very easily or automatically), names the porject with 'test<number>' or
- Steps marked draft were split from the prompt; replace them with `dotfiles ai task plan ...`.
- Files touched: `packs/default/templates/shared/gui.rs.tpl`, `packs/default/templates/arcade/audio.rs.tpl`, `src/docs.rs`, `src/cli.rs`, `docs/COMMANDS.md`, `src/queue.rs`

## Log

- 2026-12-17 08:45 prompt: <task-notification> <task-id>bmx6jpz2u</task-id> <tool-use-id>toolu_014GYoQDJ821F7wfBT6W6K6p</tool-use-id> <output-file>/private/tmp/claude-
- 2026-12-17 08:48 edited 3: packs/default/templates/shared/gui.rs.tpl, packs/default/templates/arcade/audio.rs.tpl, src/docs.rs
- 2026-12-17 09:05 prompt: PERFECT! # now my feedback ## The good: 1. Sounds work 2. seems profesional enough (i didnt check docs, but since you are better at formatti
- 2026-12-17 09:25 prompt: <task-notification> <task-id>bqjyrq2wm</task-id> <tool-use-id>toolu_01GjmzstPnjGkPckLUMwPZn5</tool-use-id> <output-file>/private/tmp/claude-
- 2026-12-17 09:25 prompt: <task-notification> <task-id>byutlq0ps</task-id> <tool-use-id>toolu_01KKW4CVx3jcCYebCYru9gNu</tool-use-id> <output-file>/private/tmp/claude-
- 2026-12-17 09:25 prompt: <task-notification> <task-id>bxn5zk1ae</task-id> <tool-use-id>toolu_019ZkFpAknQQTmbuSm1aYcmx</tool-use-id> <output-file>/private/tmp/claude-
- 2026-12-17 09:35 prompt: PERFECT! now please acutally tweak the *arcade* games, ebcasue it's literally always the exact same game, instead do this: maybe there's mar
- 2026-12-17 11:20 prompt: Using this tool: I want you to create 100+ proejcts that are comemrical ready. all you need to do is use the correct tools (CLI) and it'll w
- 2026-12-17 11:25 prompt: <task-notification> <task-id>beie99gtj</task-id> <tool-use-id>toolu_01UgH1uzXMGwN3mnpQLR3rW5</tool-use-id> <output-file>/private/tmp/claude-
- 2026-12-17 11:30 prompt: ok but none of them are pushed, none created even any public github repos remotely, pelase fix that
- 2026-12-17 11:34 prompt: Ok then just fix it: It shoudlnt take hours, it needs to push/create the github repos remotely.. I dont know why the fuck it would take so d
- 2026-12-17 11:36 prompt: Idea: setup a quick little backgorund script that continuously tries and push to a remote github repo.. it should cehck osncantly until 100%
- 2026-12-17 11:37 prompt: Idea for background job to add: it dyncamially changes the time on how much it pushes to the github repo, and dynmically change the amount (
- 2026-12-17 11:37 prompt: <task-notification> <task-id>bu409fgk6</task-id> <tool-use-id>toolu_01VZJ496yge7VfmvUYAhoPmB</tool-use-id> <output-file>/private/tmp/claude-
- 2026-12-17 11:41 prompt: please do this: add it to our workign proejct so that it is built in and handled autoamtically... this would be a great automic system. sinc
- 2026-12-17 11:43 edited 3: src/queue.rs, src/cli.rs, docs/COMMANDS.md
- 2026-12-17 11:43 edited 1: src/queue.rs
