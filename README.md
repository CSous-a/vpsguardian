# VpsGuardian

Hub local para monitorar e gerenciar VPS — algo entre um CasaOS minimalista e um painel
de servidor desktop. Construído com **Tauri 2** (Rust) + **Vue 3** (Vite).

A primeira capacidade entregue é **conectar à VPS por SSH** e mostrar o estado da máquina
em tempo real: CPU, RAM/Swap, discos, load average, uptime e info do sistema.

## Arquitetura

```
┌──────────────────────────┐         ┌──────────────────────────┐
│  Vue 3 / Vite (src/)     │  IPC    │  Tauri / Rust (src-tauri)│
│  - ServerList            │ ──────► │  - storage (vault AES)   │
│  - ServerDashboard       │ ◄────── │  - connection (SSH)      │
│  - i18n PT/EN            │         │  - metrics (parsers)     │
└──────────────────────────┘         └──────────────────────────┘
                                                │
                                                ▼ russh
                                          ┌──────────┐
                                          │   VPS    │
                                          └──────────┘
```

Credenciais ficam em `~/.config/vpsguardian/servers.enc`, criptografadas com
**AES-256-GCM** e chave derivada por **Argon2id** a partir da senha-mestra.
A senha-mestra fica em memória por 5 minutos após o unlock.

A camada `MetricsProvider` é um trait — hoje só tem `SshProvider`, no futuro vai
ganhar um `AgentProvider` (binário leve instalado na VPS) sem mudar o resto.

## Pré-requisitos

- **Rust** (stable) — `rustup`
- **Node.js** 18+ e **npm**
- Dependências do Tauri 2 no Linux: `webkit2gtk-4.1`, `libgtk-3`, `libsoup-3.0`,
  `librsvg2`, `libappindicator-gtk3`. No Fedora:
  ```
  sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel \
                   librsvg2-devel libappindicator-gtk3-devel
  ```

## Dev

```bash
npm install
npm run tauri dev
```

O Tauri inicia o Vite (`http://localhost:1420`) automaticamente.

## Build

```bash
npm run tauri build
```

## Estrutura

```
src/                    Frontend Vue
├── App.vue
├── main.js
├── router.js
├── i18n.js             PT default + EN
├── locales/{pt,en}.json
├── stores/             Pinia (vault, servers)
├── views/              ServerList, ServerDashboard
├── components/         UnlockDialog, AddServerDialog, MetricCard
└── composables/format.js

src-tauri/src/          Backend Rust
├── lib.rs              Bootstrap
├── commands.rs         Comandos expostos pro Tauri
├── error.rs
├── storage/            Vault criptografado
│   ├── crypto.rs       AES-GCM + Argon2id
│   └── vault.rs
├── connection/         Trait + SSH
│   ├── mod.rs          trait MetricsProvider
│   └── ssh.rs          SshProvider via russh
└── metrics/
    ├── mod.rs          Structs (CpuStats, MemoryStats, …)
    └── parsers.rs      Parse /proc/meminfo, /proc/stat, df, …
```

## Como funciona a coleta

A cada poll (2 s no dashboard) o `SshProvider` abre uma sessão SSH e executa um
único script bash que dumpa tudo de uma vez:

- `hostname`, `uname -srm`, `/etc/os-release`, `nproc`
- `/proc/meminfo`, `/proc/loadavg`, `/proc/uptime`
- duas amostras de `/proc/stat` com 250 ms entre elas (pra calcular % de CPU por delta)
- `df -B1 -x tmpfs -x devtmpfs -x squashfs -x overlay`

O output é separado por marcadores `===SECTION===` e parseado em Rust.
Um único round-trip por poll mantém a latência baixa em conexões lentas.

## Roadmap curto

- [ ] Persistir fingerprints de host (known_hosts)
- [ ] Histórico/gráficos (precisa decidir entre arquivo local ou sqlite)
- [ ] Agente remoto opcional (`AgentProvider`) com mTLS
- [ ] Ações: serviços systemd, top processos, docker ps, reboot
- [ ] Tray icon + alertas quando CPU/RAM passar de threshold

## Segurança

- Senha-mestra **não** é recuperável — anote.
- Por enquanto o cliente SSH usa Trust-On-First-Use (aceita qualquer host key).
  Antes de usar em rede não confiável, implementar o known_hosts (ver `connection/ssh.rs`).
