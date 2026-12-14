# Build and contribute

If you are changing search behaviour, [trace a feature to its tests](learn/trace.md) before choosing which crate to build. For a documentation change, [edit and preview the handbook](learn/writing.md). The table below maps each part of the build to its checks.

| Page | What you will find |
|---|---|
| [Build from source](building.md) | tools, the data fetch step, building the plugin zip, running the checks, building this site |
| [Contributing](contributing.md) | the ground rules, the day-to-day loop and where things are in the repository |
| [Testing without Docker](contributing/gates/testing-without-docker.md) | `scripts/lr`: how nodes run as plain processes and what each test tier covers |
| [CI](contributing/gates/ci.md) | how pull-request and main runs are tiered and why |
| [Mechanical gates](contributing/gates/mechanical-gates.md) | every automated check, what it catches and what it cannot |
| [Arithmetic gate](contributing/gates/arithmetic-gate.md) | the lint against unbounded arithmetic on values read from disk |
| [Porting workflow](contributing/gates/porting-workflow.md) | port, benchmark, optimise: the order every area follows |
| [Lucene port anchor](contributing/gates/lucene-port-anchor.md) | which upstream Lucene state the port is based on and how to list what landed since |

When a change touches upstream code, [identify the fork and version](reference/upstream-forks.md) and [check attribution](reference/licences.md) before opening a pull request.
