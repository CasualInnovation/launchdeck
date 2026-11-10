# Mermaid spike

Six diagram types, one malformed, then GitHub-style elements.

## Flowchart
```mermaid
flowchart LR
  A[Sidebar] --> B{Select project}
  B -->|exists| C[Show terminal]
  B -->|new| D[Spawn claude]
  C --> E[Header: branch]
  D --> E
```

## Sequence
```mermaid
sequenceDiagram
  participant U as User
  participant A as App
  participant T as VTE
  U->>A: select project
  A->>T: spawn claude --continue
  T-->>A: first output
  A-->>U: focus terminal
```

## State
```mermaid
stateDiagram-v2
  [*] --> Active
  Active --> Unloaded: unload
  Unloaded --> Active: reload
  Active --> [*]
```

## ER
```mermaid
erDiagram
  PROJECT ||--o{ PIN : has
  PROJECT { string path string name }
  PIN { string file }
```

## Gantt
```mermaid
gantt
  title Prototype
  dateFormat YYYY-MM-DD
  section Spikes
  Terminal :done, t2, 2026-11-10, 1d
  Markdown :active, t3, 2026-11-10, 1d
```

## Class
```mermaid
classDiagram
  class Workspace { +pins +projects +save() }
  class Project { +path +name }
  Workspace "1" --> "*" Project
```

## Malformed
```mermaid
flowchart LR
  A --> --> ???
```

## Table, tasks, code

| Crate | Licence | Used for |
|---|---|---|
| gtk4 | MIT | windows |
| vte4 | MIT | terminal |

- [x] done item
- [ ] open item
- ~~struck~~ and **bold** and `inline code` and a [link](https://example.com)

```rust
fn main() {
    println!("highlighted {}", 42);
}
```

![relative image](pic.png)

> [!NOTE]
> An alert block.
