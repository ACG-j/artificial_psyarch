# AP Learning Quickstart

The current learning bridge trains discrete AP skills: a stimulus maps to an
action label or fixed text response. TeacherOff probes must recall from AP
memory and must not read `expected_action` as the answer.

## Train From JSON

```bash
cargo run --bin ap_learn -- \
  --input docs/examples/learning/train-shapes.json \
  --agent-out target/ap-agent.json \
  --output target/train-bundle.json \
  --mode learn
```

The training request uses `FeedbackOnly` with `AutomaticExaminer`. Each
`TaskSet` item provides a `stimulus` and the `expected_action` used for scoring.
The exported skill package is written to `target/ap-agent.json`.

## Probe Without Teacher Answers

```bash
cargo run --bin ap_learn -- \
  --input docs/examples/learning/probe-red-circle.json \
  --agent-in target/ap-agent.json \
  --output target/probe-red-circle-bundle.json \
  --mode probe
```

```bash
cargo run --bin ap_learn -- \
  --input docs/examples/learning/probe-blue-square.json \
  --agent-in target/ap-agent.json \
  --output target/probe-blue-square-bundle.json \
  --mode probe
```

Probe requests use `TeacherOff` and `NoFeedback`, so they do not write memory.
The response in the output bundle should come from the previously saved skill
package.

## TUI Persistence

```bash
cargo run --release
```

The TUI uses `target/ap-tui-agent.json` as its default skill package. On startup
it loads that file if present. After running queued lessons with `Ctrl-X`, it
automatically saves the current AP memory back to the same file.

The TUI state pane shows the current memory row count and skill file path.
