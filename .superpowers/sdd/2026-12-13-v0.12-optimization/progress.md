# SDD ledger — plan: docs/superpowers/plans/2026-12-13-v0.12-optimization.md
Spec: docs/superpowers/specs/2026-12-13-v0.12-optimization-design.md
Base: snapshot v0.11.0-mobs (A761B872…)

## Rulings (setup)

- Ruling: sem git/bash (herdado) — ledger manual, workspace preservado.
- Ruling: nenhum ganho sem número — cada tarefa mede fps médio + p95 na cena fixa (seed 1337, spawn, RD 5/12) antes/depois.
- Ruling: comportamentos/visual/saves intactos; suítes existentes são o contrato.
- Ruling: sem crates novas — threads (std::thread + mpsc) e profiling por std::time.

## Pre-flight scan

- T2×T3: ambos em mesher.rs (snapshot/pool × alocação) — T3 depois da T2.
- T2×T5: render.rs é da T5; T2 só main+mesher.
- T4 (world.rs) paralela à T2.
- T6×T7: render.rs serializa (T6 antes de T7? T7 é main/opções; ok paralelo após T5).

Scan clean. Próximo: T1 (instrumentação/baseline).
