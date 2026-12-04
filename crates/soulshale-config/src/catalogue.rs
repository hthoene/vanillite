//! The rule catalogue: every deviation from Vanilla and every Soulshale setting, declared once.
//!
//! [`ServerRules`] apply to the whole server, [`WorldRules`] can be overridden per world in
//! `[worlds."<dimension>"]`. Both read their keys from the top level of `soulshale.toml`, so a
//! group key must be unique across both sets. Performance knobs live under `performance.*`.

use crate::rule::{
    AntiXrayMode, AutoOr, ColdChunks, DisabledOr, GeneratorEngine, HardwareClass, PluginRuntime,
    RedstoneImplementation, StorageLayout, VanillaOr, WorldFormat,
};
use crate::rules;

rules! {
    /// Rules and settings of server scope.
    pub struct ServerRules {
        /// The tick loop.
        tick: TickRules = "performance.tick" {
            /// Dimensions tick in parallel, each on its own thread (decision D2). Cross-dimension
            /// effects then apply at the end of the tick instead of immediately: an entity
            /// entering a portal from the overworld arrives one tick later, `execute in` other
            /// dimensions runs at the end of the tick. `false` (the `vanilla` and `technical`
            /// profiles) ticks the dimensions one after another in Vanilla's exact order.
            parallel_dimensions: bool = "parallel-dimensions", Performance, restart = true,
                vanilla = false, paper = true, spigot = true, performance = true;
        }
        /// Thread counts.
        threads: ThreadRules = "performance.threads" {
            /// Worker threads of the compute pool (world generation, lighting, saving, parallel
            /// tick phases). 0 = the cores the server may use (`performance.budget.cpu`, the
            /// cgroup CPU quota and the CPU affinity): the workers run at a lower OS priority
            /// (`compute-nice`), so the tick threads still get a core whenever they need one.
            compute: u16 = "compute", Setting, range = [0, 1024], restart = true, vanilla = 0;
            /// Nice value of the compute workers (Linux; the tick threads stay at 0). Higher
            /// values leave the CPU to the tick threads sooner: 10 gives a tick thread sharing a
            /// core with a worker about 90 % of it. 0 = the same priority as the tick threads.
            compute_nice: u8 = "compute-nice", Setting, range = [0, 19], restart = true,
                vanilla = 10;
            /// I/O threads of the network (connections, encryption, compression of outgoing
            /// packets). 0 = one per two cores, at least 2; 1 with less than two cores, so the
            /// tick keeps the only core.
            network: u16 = "network", Setting, range = [0, 64], restart = true, vanilla = 0;
            /// Threads that share a parallel phase of a world's tick (in crowds: the entity
            /// packets, the delivery of sounds and particles, the advancement checks; with players
            /// spread out: the ticking checks of the chunks for natural spawning and random
            /// ticks; the tiles of `region-threading`), the tick thread included. 0 = one per core the server may
            /// use; 1 = the tick thread alone. The other threads are tick helpers at the tick
            /// threads' OS priority (not the compute workers, which run below it). The result is
            /// the same with any number, only the speed differs.
            tick_phases: u16 = "tick-phases", Setting, range = [0, 1024], restart = true,
                vanilla = 0;
        }
        /// What the hardware allows. With less than two cores, background work (generation,
        /// light, saving) runs only between ticks and below the CPU quota, so the tick stays
        /// smooth; caches shrink under a memory limit. Only when work runs changes, never its
        /// result.
        budget: BudgetRules = "performance.budget" {
            /// CPU cores the server may use. 0 = detect: the cgroup CPU quota (`cpu.max`, Docker
            /// `--cpus`, Pterodactyl's CPU limit) and the CPU affinity.
            cpu: f64 = "cpu", Setting, range = [0.0, 1024.0], restart = true, vanilla = 0.0;
            /// Memory in MiB the server should stay far below; caches are sized from it. 0 =
            /// detect: the cgroup memory limit (`memory.max`), none without a container.
            memory: u32 = "memory", Setting, range = [0, 16_777_216], restart = true, vanilla = 0;
        }
        /// Weak hardware: at startup the server measures the speed of one core (a short
        /// calibration of about 10 to 40 ms, cached in `cache/hardware.toml` and measured again
        /// when the CPU, the cores or the limits change) and combines it with the cores, the
        /// CPU quota, the steal time and the memory. On weak hardware (a Raspberry Pi, a small
        /// VPS, one core, less than 1.5 GiB) it changes the defaults the operator did not set
        /// in `soulshale.toml` or an environment variable, without capping anything while the
        /// server has headroom: `network.compression-level` 2, and it turns the overload
        /// regulator on (`performance.overload` `tick-millis` 45, `memory-percent` 85), which
        /// sheds load only while ticks are slow or memory is short. The startup log
        /// names the class and every change. Normal and strong hardware keep the profile.
        hardware: HardwareRules = "performance.hardware" {
            /// Adapts the defaults to weak hardware. `false` (the `vanilla` and `technical`
            /// profiles) keeps the profile's values; the log then only names the class.
            auto_adapt: bool = "auto-adapt", Performance, restart = true, vanilla = false,
                paper = true, spigot = true, performance = true;
            /// The hardware class: "auto" measures it at startup; "weak", "normal" or "strong"
            /// skip the measurement.
            class: HardwareClass = "class", Setting, restart = true,
                vanilla = HardwareClass::Auto;
        }
        /// Memory of an empty server.
        memory: MemoryRules = "performance.memory" {
            /// Seconds without players after which the server frees what it can build again:
            /// the tables of the world generators, structure templates and caches (the first
            /// time 2 seconds after the start if nobody joined). What a join needs (the
            /// advancements, the spawn world's generator) is built again in the background
            /// right after the start's release and when a client pings the server list (then
            /// kept for 5 minutes after the last ping); the rest when a player logs in (new
            /// chunks then start a moment later, chunks from disk do not wait). In-game
            /// behaviour does not change; disabled keeps everything in memory.
            release_when_empty: DisabledOr<u32> = "release-when-empty", Setting,
                range = [1, 86_400], vanilla = DisabledOr::Value(60);
        }
        /// Saving.
        autosave: AutosaveRules = "performance.autosave" {
            /// Ticks between autosaves. Vanilla saves every 5 minutes of game time.
            interval: VanillaOr<u32> = "interval", Setting, range = [20, 1_728_000],
                vanilla = VanillaOr::Vanilla;
        }
        /// World storage.
        storage: StorageRules = "storage" {
            /// Folder layout of the dimensions: `"vanilla"` keeps every dimension in
            /// `<level>/dimensions/` like Vanilla and Paper; `"spigot"` puts the nether into
            /// `<level>_nether/` and the end into `<level>_the_end/` like Spigot and CraftBukkit,
            /// so the world can be opened by Spigot without conversion. A world found in the
            /// other layout is moved into this one once at startup.
            layout: StorageLayout = "layout", Setting, restart = true,
                vanilla = StorageLayout::Vanilla, spigot = StorageLayout::Spigot;
            /// Format of the chunk, entity and POI files of new worlds: `"soulshale"`, the own
            /// format (about 1.75 × smaller than Anvil, loads and saves several times faster,
            /// `soulshale export` writes a Vanilla copy), or `"anvil"`, Vanilla's region files.
            /// An existing world keeps its format unless `convert-world` is set.
            world_format: WorldFormat = "world-format", Setting, restart = true,
                vanilla = WorldFormat::Soulshale;
            /// Converts an existing world into `world-format` at startup, before it loads.
            /// The new files are read back and compared before the old ones are removed; if
            /// that fails, the world stays as it is and the server starts with it.
            convert_world: bool = "convert-world", Setting, restart = true, vanilla = false;
            /// After a conversion the original files are moved into
            /// `world-format-backup/<time>/` in the server folder instead of being deleted.
            keep_converted_files: bool = "keep-converted-files", Setting, restart = true,
                vanilla = true;
            /// zstd level of chunk records in the own format, 1 (fastest) to 19 (smallest).
            /// Takes effect for chunks saved from then on.
            compression_level: u8 = "compression-level", Performance, range = [1, 19],
                restart = true, vanilla = 3;
            /// Disk IO threads shared by all dimensions. They only read and write files;
            /// compression runs on the compute pool. More help on network volumes with high
            /// latency.
            io_threads: u16 = "io-threads", Performance, range = [1, 16], restart = true,
                vanilla = 2;
            /// Seconds after which saves of unloaded chunks are made durable (synced when
            /// `sync-chunk-writes` is on). Save rounds and `save-all flush` commit at their end.
            commit_interval: u32 = "commit-interval", Performance, range = [5, 300],
                vanilla = 30;
            /// Reads the neighbours of a loaded chunk in its 4 × 4 tile along when they lie
            /// next to it in the file, and keeps them for a short time: fewer disk reads for
            /// moving players.
            read_ahead: bool = "read-ahead", Performance, restart = true, vanilla = true;
            /// MiB of chunk records read ahead kept per dimension; under a memory limit
            /// (`performance.budget.memory`) at most 1/32 of it.
            read_cache: u32 = "read-cache", Performance, range = [0, 65_536], restart = true,
                vanilla = 64, performance = 8;
            /// Region files kept open per dimension while unused; files in use always stay
            /// open.
            max_open_files: u32 = "max-open-files", Performance, range = [16, 65_536],
                restart = true, vanilla = 256;
            /// MiB of saved chunks waiting for the disk per dimension above which no more
            /// saves are queued: changed chunks stay loaded and save rounds pause until the
            /// disk caught up. Bounds RAM on slow disks.
            max_pending_writes: u32 = "max-pending-writes", Performance, range = [4, 65_536],
                vanilla = 64;
        }
        /// Autosave without tick spikes: a save round captures the changed chunks after the
        /// world tick from the tick's remaining time, spread over as many ticks as needed.
        storage_autosave: StorageAutosaveRules = "storage.autosave" {
            /// Most microseconds of one tick spent capturing chunks for a save round; only the
            /// time left in the tick is used. ~380 chunks fit into the default.
            tick_budget: u32 = "tick-budget", Performance, range = [100, 10_000], vanilla = 500;
            /// Chunks captured per tick even when the tick has no time left, so a round ends
            /// on an overloaded server.
            min_chunks_per_tick: u32 = "min-chunks-per-tick", Performance, range = [1, 1024],
                vanilla = 16;
        }
        /// Automatic backups: zip archives of the world, made in the background from a fresh
        /// save while the server runs. Vanilla has none.
        backup: BackupRules = "backup" {
            /// Minutes between backups; disabled makes none. The first one is made one interval
            /// after the start.
            interval: DisabledOr<u32> = "interval", Setting, range = [1, 525_600],
                vanilla = DisabledOr::Disabled;
            /// Backups kept; older ones are deleted after a new one is complete. 0 keeps all.
            keep: u32 = "keep", Setting, range = [0, 10_000], vanilla = 10;
            /// Folder of the archives, relative to the server folder.
            directory: String = "directory", Setting, vanilla = "backups".to_owned();
            /// Deflate level of the archives, 1 (fast) to 9 (small); 0 stores without
            /// compression. Region files are compressed already, so higher levels gain little.
            compression_level: u8 = "compression-level", Performance, range = [0, 9],
                vanilla = 1;
        }
        /// Maintenance mode (`/soulshale maintenance`): only players with
        /// `soulshale.command.maintenance.bypass` (operators of level 3 by default) may join.
        maintenance: MaintenanceRules = "maintenance" {
            /// Message of the day in the server list while maintenance mode is on (`§` colour
            /// codes like `motd`).
            motd: String = "motd", Setting,
                vanilla = "§cMaintenance - back soon".to_owned();
            /// Message of players refused or kicked while maintenance mode is on; the reason
            /// given to `/soulshale maintenance` follows on its own line.
            kick_message: String = "kick-message", Setting,
                vanilla = "The server is under maintenance. Please come back later.".to_owned();
        }
        /// Restarts (`/soulshale restart`): a countdown, then the server saves and exits with
        /// `exit-code`, which a process manager (Docker, systemd, a panel) restarts.
        restart: RestartRules = "restart" {
            /// Exit code of a restart. A plain stop exits with 0, so a process manager that
            /// restarts only on failure (`Restart=on-failure`, Docker `on-failure`) restarts
            /// after this code but not after `/stop`.
            exit_code: u8 = "exit-code", Setting, range = [0, 255], vanilla = 75;
            /// Times of day (`HH:MM`, the server's local time) of automatic restarts, each with
            /// a countdown of `countdown` seconds before it. Empty: none.
            schedule: Vec<String> = "schedule", Setting, vanilla = Vec::new();
            /// Seconds of the countdown of `/soulshale restart` without seconds and of the
            /// scheduled restarts.
            countdown: u32 = "countdown", Setting, range = [0, 86_400], vanilla = 60;
        }
        /// Chunk pregeneration (`/soulshale pregen`).
        pregen: PregenRules = "pregen" {
            /// Chunks one world generates at once for a pregeneration. More finish sooner but
            /// hold more memory; new chunks wait while a tick takes more than 80 % of its time,
            /// so players never lag for it.
            max_chunks_in_flight: u32 = "max-chunks-in-flight", Performance,
                range = [1, 1024], vanilla = 64;
        }
        /// The watchdog that detects a hanging server. The hard limit is `max-tick-time` in
        /// `server.properties`.
        watchdog: WatchdogRules = "watchdog" {
            /// Seconds without a finished tick after which a first warning is logged.
            early_warning_after: DisabledOr<u32> = "early-warning-after", Setting,
                range = [1, 3600], vanilla = DisabledOr::Value(10);
            /// Seconds between further warnings while the server hangs.
            warning_interval: u32 = "warning-interval", Setting, range = [1, 3600], vanilla = 5;
        }
        /// The server log.
        logging: LoggingRules = "logging" {
            /// Also write the console's log lines, without colours, to `logs/latest.log` like
            /// Vanilla; at the start the previous file is compressed to
            /// `logs/<yyyy-MM-dd>-<n>.log.gz`. Plugins that read or share the server log need it.
            file: bool = "file", Setting, restart = true, vanilla = true;
        }
        /// Limits against abuse.
        security: SecurityRules = "security" {
            /// Logins accepted into the game per tick. Protects the tick from join floods.
            max_joins_per_tick: u32 = "max-joins-per-tick", Security, range = [1, 1000],
                vanilla = 5;
            /// Packets per second a client may send of each kind (movement, interaction,
            /// inventory, answers to the server's pings, the rest), averaged over
            /// `packet-rate-interval`; a client above it is kicked
            /// (`disconnect.exceeded_packet_rate`). Like Paper's packet limiter (Vanilla: no
            /// limit). Chat, commands and plugin messages have tighter limits of their own.
            max_packet_rate: u32 = "max-packet-rate", Security, range = [20, 65_535],
                restart = true, vanilla = 500;
            /// Seconds `max-packet-rate` is averaged over, so that bursts pass (a lag spike that
            /// delivers many packets at once). Like Paper's packet limiter interval.
            packet_rate_interval: u32 = "packet-rate-interval", Security, range = [1, 60],
                restart = true, vanilla = 7;
            /// Packets of one playing client that may wait for the world (Vanilla: no limit).
            /// A client whose packets fill it is kicked (`disconnect.exceeded_packet_rate`);
            /// the default holds about a minute of a playing client's packets, so lag spikes
            /// of the server never kick.
            max_inbound_packets: u32 = "max-inbound-packets", Security,
                range = [256, 1_000_000], restart = true, vanilla = 4096;
            /// Connections that have not finished logging in, in total (Vanilla: no limit).
            /// More are closed at once, so connections that never finish their login cannot
            /// take the room of players. At most 8 of them per IP address (IPv6: per /64).
            max_pending_connections: u32 = "max-pending-connections", Security,
                range = [16, 100_000], restart = true, vanilla = 256;
            /// New connections per IP address (IPv6: per /64) within 10 seconds, server list
            /// pings included (Vanilla: no limit); more are closed at once. Loopback addresses
            /// and a proxy that sends valid forwarding data (`proxy.velocity-secret`) are
            /// exempt. 0 turns the limit off.
            max_new_connections_per_ip: u32 = "max-new-connections-per-ip", Security,
                range = [0, 100_000], restart = true, vanilla = 40;
            /// Bytes per second a client may send, counted after decompression, with bursts of
            /// eight seconds plus one largest packet (Vanilla: no limit). A client above it is
            /// kicked (`disconnect.exceeded_packet_rate`). Playing clients send a few KiB per
            /// second. 0 turns the limit off.
            max_inbound_bytes_per_second: u32 = "max-inbound-bytes-per-second", Security,
                range = [0, 1_073_741_824], restart = true, vanilla = 1_048_576;
            /// Seconds a client's connection may accept no data the server sends before it is
            /// closed (Vanilla: no limit), so clients that stop reading do not hold sockets and
            /// memory.
            write_timeout: u32 = "write-timeout", Security, range = [5, 3600], restart = true,
                vanilla = 30;
        }
        /// Remote administration: RCON (`enable-rcon`, `rcon.port`, `rcon.password`) and Query
        /// (`enable-query`, `query.port`) of `server.properties`, with the limits of SEC-24.
        admin: AdminRules = "admin" {
            /// Address RCON listens on. Vanilla listens on `server-ip` (all interfaces when
            /// empty); Soulshale listens on the loopback interface unless this is changed.
            /// Empty = `server-ip` like Vanilla.
            rcon_bind: String = "rcon-bind", Security, restart = true,
                vanilla = String::from("127.0.0.1");
            /// Shortest `rcon.password` accepted; with a shorter one RCON stays off (Vanilla
            /// only refuses an empty password).
            rcon_min_password_length: u32 = "rcon-min-password-length", Security,
                range = [1, 1024], restart = true, vanilla = 8;
            /// Failed RCON logins per IP address and minute; after that, connections of the
            /// address are closed at once until the minute is over (Vanilla: no limit).
            rcon_max_failed_logins: u32 = "rcon-max-failed-logins", Security,
                range = [1, 10_000], restart = true, vanilla = 5;
            /// RCON connections open at the same time (Vanilla: no limit).
            rcon_max_connections: u32 = "rcon-max-connections", Security, range = [1, 1024],
                restart = true, vanilla = 16;
            /// Address Query listens on. Vanilla listens on `server-ip`; Soulshale listens on
            /// the loopback interface unless this is changed (set `0.0.0.0` for public server
            /// lists). Empty = `server-ip` like Vanilla.
            query_bind: String = "query-bind", Security, restart = true,
                vanilla = String::from("127.0.0.1");
            /// Query packets answered per IP address and second; more are dropped (Vanilla:
            /// no limit). Keeps the UDP listener from being used for reflection.
            query_max_packets_per_second: u32 = "query-max-packets-per-second", Security,
                range = [1, 10_000], restart = true, vanilla = 20;
        }
        /// Limits of command parsing and tab completion (SEC-04, SEC-11).
        commands: CommandRules = "commands" {
            /// Longest command line that is parsed (Vanilla: the packet's 32767 characters).
            max_command_length: u32 = "max-command-length", Security, range = [16, 32767],
                vanilla = 32767;
            /// Longest tab completion input; longer requests get no suggestions (Vanilla
            /// accepts 32500 characters).
            max_suggestion_input: u32 = "max-suggestion-input", Security, range = [16, 32500],
                vanilla = 2048;
            /// Suggestions per answer.
            max_suggestions: u32 = "max-suggestions", Security, range = [1, 10000],
                vanilla = 1000;
            /// Characters of a message argument (`say`, `msg`, `kick`).
            max_message_length: u32 = "max-message-length", Security, range = [16, 32767],
                vanilla = 256;
            /// Nesting depth of SNBT in arguments.
            max_nbt_depth: u32 = "max-nbt-depth", Security, range = [1, 512], vanilla = 512;
            /// Nodes of an NBT path.
            max_nbt_path_nodes: u32 = "max-nbt-path-nodes", Security, range = [1, 4096],
                vanilla = 256;
            /// Options inside one entity selector `[...]`.
            max_selector_options: u32 = "max-selector-options", Security, range = [1, 1024],
                vanilla = 64;
            /// Entity selectors inside one message argument.
            max_message_selectors: u32 = "max-message-selectors", Security, range = [0, 256],
                vanilla = 16;
            /// Nested redirects followed while parsing one command.
            max_redirect_depth: u32 = "max-redirect-depth", Security, range = [1, 1024],
                vanilla = 64;
            /// Paper's `/version` (also `/ver` and `/about`): the server's version or that of
            /// a plugin, for everyone with `bukkit.command.version` (all players by default);
            /// Vanilla's version dump moves to `/minecraft:version`. Off, `/version` is
            /// Vanilla's command for operators. `/plugins` is always there.
            bukkit_commands: bool = "bukkit-commands", Setting, restart = true,
                vanilla = false, paper = true, spigot = true;
            /// Commands refused for a broken signature count toward
            /// `command-spam-threshold-seconds` like any other command (Vanilla counts only
            /// the commands that pass the signature check).
            count_refused_commands: bool = "count-refused-commands", Security, restart = true,
                vanilla = false, paper = true, spigot = true;
            /// Written books fill in the `nbt`, `score` and `selector` parts of their pages for
            /// every player who opens them, like Vanilla. Off, only players with permission
            /// level 2 or more get them filled in; for others the pages stay as written.
            book_resolution_for_everyone: bool = "book-resolution-for-everyone", Security,
                restart = true, vanilla = true, paper = false;
            /// A command that does not parse gets a single error message: the error and, on
            /// a second line, where it is in the command (Paper). Vanilla sends them as two
            /// messages.
            joined_parse_error: bool = "joined-parse-error", Setting, restart = true,
                vanilla = false, paper = true;
        }
        /// Survival: time and weather.
        survival: SurvivalRules = "performance.survival" {
            /// Ticks between the game time packets every player gets (Vanilla: every second).
            /// Clients run the clocks themselves in between; a longer interval saves traffic
            /// with many players, the game time on the client may then lag behind a little.
            time_sync_interval: u32 = "time-sync-interval", Performance, range = [1, 1200],
                vanilla = 20, performance = 60;
        }
        /// Redstone.
        redstone: RedstoneRules = "performance.redstone" {
            /// The redstone wire implementation. "vanilla" is tick-exact. "alternate-current"
            /// follows Alternate Current (by Space Walker, MIT): a change computes the power of
            /// the whole connected wire network in one pass and then updates every block
            /// around the changed wires once, instead of Vanilla's recursive updates with
            /// thousands of redundant ones. Final wire powers are the same as Vanilla's, but
            /// the order of the neighbour and shape updates differs: it follows the direction
            /// power flows in (front, back, right, left, down, up of each wire, wires nearest
            /// the change first) instead of Vanilla's location-dependent hash order, so a
            /// circuit behaves the same in every rotation and place, but contraptions that
            /// depend on Vanilla's update order (some piston and observer builds) can behave
            /// differently. Wires powered only by blocks update north first. Only the
            /// `performance` profile uses it (Paper's own default is its vanilla wire); set
            /// "vanilla" there if such a contraption breaks.
            implementation: RedstoneImplementation = "implementation", Performance,
                restart = true, vanilla = RedstoneImplementation::Vanilla,
                performance = RedstoneImplementation::AlternateCurrent;
        }
        /// Development and test helpers. Never needed on a production server.
        debug: DebugRules = "debug" {
            /// In-process fake players (`TestBot`, `TestBot2`, ...) that join over virtual
            /// connections, walk in a circle around the spawn and sneak now and then, so a
            /// single tester sees other players. Virtual connections need no authentication,
            /// so keep this at 0 outside test servers.
            test_bots: u8 = "test-bots", Setting, range = [0, 16], restart = true, vanilla = 0;
            /// Records the players' sessions in the overworld for `cargo xtask parity replay`,
            /// which plays them again in Vanilla and Soulshale and compares both tick by tick.
            /// When the first player joins, the world is saved and the overworld's chunks are
            /// copied (the overworld tick waits for the copy); then every tick the players'
            /// serverbound play packets are written, until the last player has left. Chat,
            /// commands, signs, books and plugin messages are left out, and players get
            /// anonymous ids instead of their names, addresses and UUIDs. `/soulshale session
            /// mark [<note>]` marks the running session for checking; `meta.json` also counts
            /// what the players did (activity score), so busy sessions can be picked first. The
            /// replay viewer (`replay-library`) plays recordings in game.
            session_recording: bool = "session-recording", Setting, restart = true,
                vanilla = false;
            /// Folder of the session recordings, relative to the server folder: one folder per
            /// session (`<start time>/` with `world/`, `meta.json`, `packets.jsonl`).
            session_recording_dir: String = "session-recording-dir", Setting, restart = true,
                vanilla = "recordings".to_owned();
            /// Minutes between two checkpoints of a running session recording: the
            /// chunks around the recorded players with their entities, and the players' state,
            /// written as Anvil into `checkpoints/<tick>/` in the background, so the replay can
            /// start a segment from each checkpoint. 0 turns them off.
            session_checkpoint_minutes: u32 = "session-checkpoint-minutes", Setting, range = [0, 1440],
                restart = true, vanilla = 10;
            /// The replay viewer (`/soulshale replay`): folder of the recording library,
            /// relative to the server folder (one session recording per folder, as
            /// `session-recording` writes them). A recording loads into the world `replay` and
            /// plays tick by tick with its players as in-process players. All players of the
            /// server watch in creative mode and cannot change any world; players with the
            /// permission `soulshale.command.replay` (default: operator level 3) control it
            /// with hotbar items and menus (recordings by source server, play, speed, seek,
            /// follow a player), the others may follow a player and read the info. Empty turns
            /// it off.
            replay_library: String = "replay-library", Setting, restart = true,
                vanilla = String::new();
        }
        /// Outgoing packets. The compression threshold stays `network-compression-threshold` in
        /// `server.properties`.
        network: NetworkRules = "network" {
            /// zlib level of compressed packets: 1 (fastest) to 9 (smallest) as in zlib, 10 to
            /// 12 smaller still but many times slower (a chunk packet takes about 15 times as
            /// long at 10 as at 4). "auto": level 4; while a player's connection is slower than
            /// what is sent (a slow upload), its chunk packets get the smallest of the levels 6,
            /// 9 and 10 that still compresses at least four times as fast as the connection
            /// carries the data, measured per connection: 4 to 10 % fewer bytes, and the CPU
            /// never holds the connection up. With a single network thread always level 4. A
            /// chunk packet compressed at a slower level is kept and serves every player.
            compression_level: AutoOr<u8> = "compression-level", Performance, range = [1, 12],
                restart = true, vanilla = AutoOr::Auto;
        }
        /// Player info forwarding from a proxy in front of the server: Velocity "modern"
        /// forwarding (also used by `soulshale-proxy`) or `BungeeCord` "legacy" forwarding.
        proxy: ProxyRules = "proxy" {
            /// Shared secret of modern forwarding (the proxy's `forwarding.secret`). Empty turns
            /// forwarding off. With a secret, players' identities and addresses come from the
            /// proxy, signed with it; `online-mode` then only applies to direct connections.
            velocity_secret: String = "velocity-secret", Setting, restart = true, secret = true,
                vanilla = String::new();
            /// `BungeeCord` forwarding (Spigot's `settings.bungeecord`), for `BungeeCord`,
            /// Waterfall and Velocity with `player-info-forwarding-mode = "legacy"` or
            /// `"bungeeguard"`: players' addresses, UUIDs and skins come from the proxy in the
            /// handshake, and `online-mode` only applies to direct connections. The data is not
            /// signed: without `bungeeguard-tokens`, anyone who reaches the server's port can
            /// join as any player, so let only the proxy reach it (firewall). Prefer
            /// `velocity-secret` where the proxy supports it.
            bungeecord: bool = "bungeecord", Setting, restart = true, vanilla = false;
            /// With `bungeecord`, the tokens of the `BungeeGuard` proxy plugin (or Velocity's
            /// `bungeeguard` mode, whose token is its forwarding secret) the proxy must present;
            /// a login without one of them is refused. Empty: no check. Like the `BungeeGuard`
            /// backend plugin, which is not needed on Soulshale.
            bungeeguard_tokens: Vec<String> = "bungeeguard-tokens", Setting, restart = true,
                secret = true, vanilla = Vec::new();
            /// With forwarding on, also accept players who connect directly instead of through
            /// the proxy. They are authenticated with the session server only in `online-mode`;
            /// with `online-mode=false` a direct player can join under any name (a warning is
            /// logged at startup). Off: they are refused.
            allow_direct_connections: bool = "allow-direct-connections", Setting, restart = true,
                vanilla = false;
        }
        /// Clients of older Minecraft versions (`soulshale-multiversion`): their packets are
        /// translated to the server's version and back, like with ViaVersion.
        multiversion: MultiversionRules = "multiversion" {
            /// Older versions whose clients may join: `"all"` (every version this build
            /// translates, currently 1.20 to 26.2), `"none"`, or a comma-separated list of
            /// releases such as `"1.21.4, 26.2"` (a release accepts every release of its
            /// protocol). Clients of the server's own version are not translated and pay
            /// nothing.
            versions: String = "versions", Setting, restart = true,
                vanilla = String::from("all");
        }
        /// Native plugins in `plugins/`: packages with a `plugin.toml` and a library built
        /// against the plugin API. Plugins are trusted code with the server's rights.
        plugins: PluginRules = "plugins" {
            /// Load the plugins in `plugins/`.
            enabled: bool = "enabled", Setting, restart = true, vanilla = true;
            /// A crash inside a plugin's code (a fatal signal or a watchdog kill) is recorded in
            /// `plugins/.crashed`. By default the server then refuses to start and names the
            /// plugin, until its library changes, it is removed or `plugins/.crashed` is
            /// deleted. `true` starts without that plugin instead (for example so a supervisor
            /// such as Docker or systemd brings the server back), which leaves the server
            /// running without what the plugin protects, such as anti-cheat or region checks.
            skip_crashed: bool = "skip-crashed", Setting, restart = true, vanilla = false;
            /// Development: the console command `soulshale plugin reload <id>` loads a new
            /// build of a plugin at runtime and moves its state. Old builds stay in memory.
            /// Not for production servers.
            development: bool = "development", Setting, restart = true, vanilla = false;
            /// Pinned SHA-256 hashes of plugin libraries, `id=hex,id=hex`. A plugin whose
            /// library has another hash is refused.
            pins: String = "pins", Security, restart = true, vanilla = String::new();
            /// Which build loads the plugins. The Linux release archives and the Docker image
            /// run a static build, which cannot load libraries, and ship `soulshale-gnu` (built
            /// from the same commit against glibc) next to it: `"auto"` starts `soulshale-gnu`
            /// in its place when `plugins/` holds plugins (packages or Paper/Spigot jars),
            /// `"gnu"` always, `"static"` never (plugins are then not loaded). Other builds load
            /// plugins themselves and ignore this.
            runtime: PluginRuntime = "runtime", Setting, restart = true,
                vanilla = PluginRuntime::Auto;
        }
        /// Paper and Spigot plugins (`plugins/*.jar` with a `plugin.yml` or
        /// `paper-plugin.yml`). They run on the Bukkit layer (soulshale-bukkit), a native plugin
        /// that hosts a Java virtual machine; without such jars nothing of it exists.
        bukkit: BukkitRules = "plugins.bukkit" {
            /// When `plugins/` holds Paper or Spigot plugins and the layer is not installed,
            /// download the layer release made for this Soulshale version into
            /// `plugins/bukkit/` and, without a Java 25 runtime, Eclipse Temurin into
            /// `plugins/bukkit/runtime/` (both checked by SHA-256). Off (offline servers): the
            /// log says what to download and where to put it.
            auto_setup: bool = "auto-setup", Setting, restart = true, vanilla = true;
            /// When the installed layer (`plugins/bukkit/`) is older than the release made for
            /// this Soulshale version, replace it at startup with that release (checked by
            /// SHA-256; the Java runtime and the layer's `config.toml` stay). Off for a layer you
            /// installed or built yourself: it is then never replaced. Downloads also need
            /// `auto-setup`.
            auto_update: bool = "auto-update", Setting, restart = true, vanilla = true;
            /// Allowed Paper and Spigot plugin jars by SHA-256, comma-separated (`hex` or
            /// `name=hex`). Empty: every Bukkit jar in `plugins/` loads, and the first one
            /// makes the server install and start the layer with its Java runtime. Set: the
            /// layer only starts when every Bukkit jar in `plugins/` has a listed hash;
            /// otherwise the log names each jar with its hash and no Java runtime starts.
            pins: String = "pins", Security, restart = true, vanilla = String::new();
        }
        /// Bedrock Edition players (`soulshale-bedrock`): a RakNet listener on UDP that
        /// translates Bedrock clients into virtual connections. The address is `server-ip`.
        bedrock: BedrockRules = "bedrock" {
            /// Accept Bedrock players.
            enabled: bool = "enabled", Setting, restart = true, vanilla = false;
            /// UDP and TCP port (Bedrock 1.26.60 and newer join over NetherNet, which needs
            /// both). Bedrock's default is 19132.
            port: u16 = "port", Setting, range = [1, 65535], restart = true, vanilla = 19132;
            /// Require an Xbox Live login. Off accepts any identity a client claims: only for
            /// tests on closed networks.
            online_mode: bool = "online-mode", Security, restart = true, vanilla = true;
            /// Oldest Bedrock network protocol that may join. 0 accepts every Bedrock version
            /// this build supports (listed at startup); e.g. 2225 admits only Bedrock 1.26.60
            /// and newer.
            min_protocol: u32 = "min-protocol", Setting, range = [0, 100_000], restart = true,
                vanilla = 0;
            /// Prefix of Bedrock players' Java names, so they never collide with Java accounts.
            /// Bedrock players get the UUID `00000000-0000-0000-xxxx-xxxxxxxxxxxx` of their XUID
            /// (like Floodgate); whitelist and operators use that UUID.
            name_prefix: String = "name-prefix", Setting, restart = true,
                vanilla = String::from(".");
            /// Bedrock connections per IP address.
            max_connections_per_ip: u32 = "max-connections-per-ip", Security,
                range = [1, 1000], restart = true, vanilla = 8;
            /// Packets per second a Bedrock client may send before it is kicked.
            max_packets_per_second: u32 = "max-packets-per-second", Security,
                range = [50, 100_000], restart = true, vanilla = 1000;
            /// Largest chunk radius granted to Bedrock clients.
            max_view_distance: u8 = "max-view-distance", Performance, range = [2, 32],
                restart = true, vanilla = 12;
            /// Translated chunk sections kept for all Bedrock players (each section is
            /// translated once for every viewer). About 4 KiB each.
            chunk_cache_sections: u32 = "chunk-cache-sections", Performance,
                range = [0, 1_048_576], restart = true, vanilla = 16_384;
            /// Threads of the Bedrock frontend.
            threads: u16 = "threads", Performance, range = [1, 64], restart = true, vanilla = 2;
        }
        /// Chat. Spam thresholds are `chat-spam-threshold-seconds` and
        /// `command-spam-threshold-seconds` in `server.properties`.
        chat: ChatRules = "chat" {
            /// Signed messages a player may have received without acknowledging them before it
            /// is kicked (`too_many_pending_chats`).
            max_pending_messages: u32 = "max-pending-messages", Security,
                range = [64, 65536], vanilla = 4096;
        }
    }
}

rules! {
    /// Rules of one world. Overridable per world in `[worlds."<dimension>"]`.
    pub struct WorldRules {
        /// Deterministic Vanilla mechanics that are commonly called exploits (decision D1).
        /// `true` keeps Vanilla's behaviour.
        exploits: ExploitRules = "exploits" {
            /// TNT can be duplicated with pistons and slime or honey blocks.
            tnt_duplication: bool = "tnt-duplication", Exploit, vanilla = true, paper = false;
            /// Carpets can be duplicated with pistons.
            carpet_duplication: bool = "carpet-duplication", Exploit, vanilla = true, paper = false;
            /// Rails can be duplicated with pistons.
            rail_duplication: bool = "rail-duplication", Exploit, vanilla = true, paper = false;
            /// Pistons without a head can be created.
            headless_pistons: bool = "headless-pistons", Exploit, vanilla = true, paper = false;
            /// Bedrock and end portal frames can be broken with pistons and explosions.
            break_unbreakable_blocks: bool = "break-unbreakable-blocks", Exploit,
                vanilla = true, paper = false;
            /// Falling blocks can be duplicated through end portals.
            gravity_block_duplication: bool = "gravity-block-duplication", Exploit,
                vanilla = true, paper = false;
            /// String can be duplicated with tripwire mechanics.
            string_duplication: bool = "string-duplication", Exploit, vanilla = true, paper = false;
            /// End crystals can be made invulnerable.
            invulnerable_end_crystals: bool = "invulnerable-end-crystals", Exploit,
                vanilla = true, paper = false;
        }
        /// View and simulation distance of this world.
        distances: DistanceRules = "performance.distances" {
            /// View distance in chunks; "vanilla" uses `view-distance` of server.properties.
            view_distance: VanillaOr<u8> = "view-distance", Performance, range = [2, 32],
                vanilla = VanillaOr::Vanilla;
            /// Simulation distance in chunks; "vanilla" uses `simulation-distance` of
            /// server.properties. The performance profile sets 8: the 128-block sphere mob farms
            /// are built for keeps ticking, a third fewer chunks tick per player.
            simulation_distance: VanillaOr<u8> = "simulation-distance", Performance,
                range = [2, 32], vanilla = VanillaOr::Vanilla, performance = VanillaOr::Value(8);
        }
        /// Entity tracking: how far away players see entities. Ranges are in blocks and still
        /// capped by the view distance. "vanilla" uses the entity type's own range scaled by
        /// `entity-broadcast-range-percentage`. Entity types are grouped by their mob category:
        /// `monster`, the animal categories (creatures, ambient and water mobs) and `misc`.
        tracking: TrackingRules = "performance.entity-tracking" {
            /// Tracking range of players.
            player_range: VanillaOr<u16> = "player-range", Performance, range = [8, 512],
                restart = true, vanilla = VanillaOr::Vanilla, paper = VanillaOr::Value(128),
                spigot = VanillaOr::Value(128), performance = VanillaOr::Value(128);
            /// Tracking range of animals, ambient and water mobs.
            animal_range: VanillaOr<u16> = "animal-range", Performance, range = [8, 512],
                restart = true, vanilla = VanillaOr::Vanilla, paper = VanillaOr::Value(96),
                spigot = VanillaOr::Value(96), performance = VanillaOr::Value(80);
            /// Tracking range of monsters.
            monster_range: VanillaOr<u16> = "monster-range", Performance, range = [8, 512],
                restart = true, vanilla = VanillaOr::Vanilla, paper = VanillaOr::Value(96),
                spigot = VanillaOr::Value(96), performance = VanillaOr::Value(96);
            /// Tracking range of everything else (items, projectiles, vehicles, decorations).
            misc_range: VanillaOr<u16> = "misc-range", Performance, range = [8, 512],
                restart = true, vanilla = VanillaOr::Vanilla, paper = VanillaOr::Value(96),
                spigot = VanillaOr::Value(96), performance = VanillaOr::Value(64);
            /// Overload protection: while a world tick takes longer than this many
            /// milliseconds (smoothed), movement updates of tracked entities (position,
            /// rotation, head) are sent less often, up to `overload-max-interval-scale` times
            /// their Vanilla interval, and back at the Vanilla rate once ticks are fast again.
            /// Spawns, removals and entity data are never delayed. "disabled" keeps Vanilla's
            /// intervals: an overloaded server then slows down like Vanilla.
            overload_tick_millis: DisabledOr<u32> = "overload-tick-millis", Performance,
                range = [1, 1000], vanilla = DisabledOr::Disabled,
                performance = DisabledOr::Value(45);
            /// Largest factor on the movement update interval under overload.
            overload_max_interval_scale: u32 = "overload-max-interval-scale", Performance,
                range = [1, 20], vanilla = 4;
        }
        /// Crowd mode: thousands of players in one place. Players far from a viewer are
        /// updated less often, each player sees only the nearest players and the locator bar
        /// updates less often, so the work and traffic of a crowd grow with players × the
        /// visible ones instead of players². Off in every profile but `crowd`; while off it
        /// costs nothing.
        crowd: CrowdRules = "performance.crowd" {
            /// Players farther than this many blocks (horizontally) from a viewer are in its
            /// far tier: their movement, rotation and head reach that viewer every
            /// `far-interval` ticks instead of with every Vanilla update. Coming nearer, the
            /// viewer gets their exact position at once. Deviation: far players move less
            /// smoothly (the client interpolates between the updates). "disabled" sends every
            /// player's movement to everyone at Vanilla's rate.
            near_radius: DisabledOr<u16> = "near-radius", Performance, range = [8, 512],
                restart = true, vanilla = DisabledOr::Disabled,
                crowd = DisabledOr::Value(24);
            /// Ticks between two movement updates of a far player (`near-radius`).
            far_interval: u8 = "far-interval", Performance, range = [2, 64], restart = true,
                vanilla = 8;
            /// Players each player sees at most: only the nearest ones are spawned for it
            /// (with some slack, so the set does not change at every step); the others stay in
            /// the tab list and on the locator bar. Deviation: players beyond the limit are
            /// invisible. Bounds the traffic of a crowd to players × this value. "disabled"
            /// shows every player within the tracking range.
            max_visible_players: DisabledOr<u32> = "max-visible-players", Performance,
                range = [8, 100_000], restart = true, vanilla = DisabledOr::Disabled,
                crowd = DisabledOr::Value(256);
            /// Ticks between two position updates of a player on the locator bar (changes of
            /// visibility, team colour and view still apply at once). Deviation: with more than
            /// 1, the locator bar follows moving players with a delay of up to this many ticks.
            waypoint_interval: u8 = "waypoint-interval", Performance, range = [1, 100],
                vanilla = 1, crowd = 10;
        }
        /// Server-side checks of player movement (Vanilla's `ServerGamePacketListenerImpl`).
        movement: MovementRules = "movement" {
            /// Players that move faster than Vanilla allows are teleported back ("moved too
            /// quickly"). Vanilla's `playerMovementCheck` game rule.
            too_fast_check: bool = "too-fast-check", Security, vanilla = true;
            /// The "moved too quickly" check also applies while gliding with an elytra.
            /// Vanilla's `elytraMovementCheck` game rule.
            elytra_too_fast_check: bool = "elytra-too-fast-check", Security, vanilla = true;
            /// The "moved too quickly" check counts the moves a client sent in real time.
            /// Vanilla allows one move's distance per move packet handled since the last tick,
            /// but counts a batch of more than 5 as a single packet: on a lagging server, or
            /// behind a link that delivers packets in bursts, a player flying fast is teleported
            /// back. Deviation: up to 20 packets of a batch count as long as the client sent no
            /// more moves than 20 per second of real time (with a burst of up to 20); a client
            /// that sends more is still counted like Vanilla.
            too_fast_lag_compensation: bool = "too-fast-lag-compensation", Fix,
                vanilla = false, paper = true, spigot = true;
            /// Players whose movement does not match the server's collision result ("moved
            /// wrongly") or that move into a block are teleported back, like Vanilla's
            /// `handleMovePlayer`. Off accepts every move that passes the other checks.
            wrong_movement_check: bool = "wrong-movement-check", Security, vanilla = true;
            /// Players floating in the air (or steering a vehicle through it) longer than
            /// Vanilla allows are kicked unless `allow-flight` is on.
            flying_kick: bool = "flying-kick", Security, vanilla = true;
        }
        /// World generation: the generator a world is created with. The choice is stored in
        /// the world (`level.dat`) when it is created and wins on every later start, so a
        /// changed value or profile never switches an existing world unless `switch` is on.
        generation: GenerationRules = "generation" {
            /// A named plugin generator for this world: `plugin:<name>[:<id>]` (registered by a
            /// native plugin) or `bukkit:<Plugin>[:<id>]` (a Bukkit plugin's
            /// `getDefaultWorldGenerator`, like `worlds.<name>.generator` of bukkit.yml); the
            /// id is passed to the plugin. Empty: the server's generator (`level-type`, an
            /// extra world's `generator`). A world whose plugin generator is missing does not
            /// start; it is never generated with another generator.
            generator: String = "generator", Setting, restart = true, vanilla = String::new();
            /// How the built-in generator computes new chunks: "exact" is Vanilla's terrain
            /// bit for bit (the only engine so far).
            engine: GeneratorEngine = "engine", Performance, restart = true,
                vanilla = GeneratorEngine::Exact;
            /// Lets an existing world take a changed `generator` or `engine`: new chunks come
            /// from the new one, and the terrain does not fit at the border to the chunks
            /// generated before (steps, cut caves). Off keeps what the world was created with
            /// and logs the difference.
            switch: bool = "switch", Setting, restart = true, vanilla = false;
        }
        /// Chunk loading, generation and unloading.
        chunks: ChunkRules = "performance.chunks" {
            /// Ticks a chunk stays loaded after no player or ticket needs it, so walking back
            /// does not load it again.
            unload_delay: u16 = "unload-delay", Performance, range = [0, 6000], vanilla = 100,
                performance = 40;
            /// Background chunk jobs (loads, generation steps, light) in flight per world. Higher
            /// values load faster with many players at the cost of memory for queued work.
            max_jobs: u16 = "max-jobs", Performance, range = [1, 4096], vanilla = 64;
            /// Fills a joining player's view faster, at the pace its client asks for: the first
            /// batch goes out the moment the player is placed (Vanilla waits for the next
            /// tick), carries all ready chunks around the spawn (as Vanilla sends to an
            /// in-process client), and while no batch is unacknowledged a tick's chunks go out
            /// as several small batches, so the client's chunks-per-tick estimate settles
            /// sooner. The chunks per tick stay within the client's request. A chunk goes out
            /// once it is full, not once its neighbours are full and it ticks as in Vanilla:
            /// sooner where generating or loading is the bottleneck, at the cost of light
            /// updates following it. Deviation: the client gets chunks earlier than from
            /// Vanilla, so a block or light changed meanwhile arrives as an update instead of
            /// inside the chunk (same world). `false` (the `vanilla` and `technical` profiles)
            /// sends Vanilla's one batch per tick, 9 chunks first, from the tick after the join,
            /// each chunk once it ticks.
            fast_view_fill: bool = "fast-view-fill", Performance, vanilla = false,
                paper = true, spigot = true, performance = true;
            /// Chunks per tick a player gets at least while chunks are ready for it, whatever its
            /// client asks for. The Vanilla client counts the time its chunks spend on the
            /// network as its own work, so behind a slow link it asks for only about a seventh
            /// of what the link carries and the view fills that much slower. The server still
            /// sends no faster than the connection drains. A slow client gets up to this many
            /// chunks per tick to process, as from Vanilla before its first answer. `0` (the
            /// `vanilla` and `technical` profiles) sends only what the client asks for.
            min_rate: u8 = "min-chunks-per-tick", Performance, range = [0, 64], vanilla = 0,
                paper = 9, spigot = 9, performance = 9;
            /// Most chunks per second sent to a player whose view moves (it crossed a chunk
            /// border in the last 2 seconds without a teleport), like Paper's
            /// `player-max-chunk-send-rate`; a joining, teleported or standing player gets its
            /// view at full speed. Deviation: a player flying faster than the limit carries
            /// meets the edge of its chunks sooner and waits there. "disabled" = Vanilla.
            max_send_rate: DisabledOr<u16> = "player-max-send-rate", Performance,
                range = [1, 10000], vanilla = DisabledOr::Disabled,
                paper = DisabledOr::Value(75), performance = DisabledOr::Value(75);
            /// Most chunks per second a moving player's view may newly load or generate, like
            /// Paper's `player-max-chunk-load-rate`: the player's load and simulation tickets
            /// follow it one chunk at a time, each step once the chunks entering its loaded
            /// area fit into the rate (up to one second of it kept); a joining or teleported
            /// player loads at once. Deviation: a player flying faster than the limit carries waits at the edge
            /// of its loaded chunks, and the chunks behind it stay loaded and ticking a moment
            /// longer. "disabled" = Vanilla.
            max_load_rate: DisabledOr<u16> = "player-max-load-rate", Performance,
                range = [1, 10000], vanilla = DisabledOr::Disabled,
                paper = DisabledOr::Value(100), performance = DisabledOr::Value(100);
            /// Decorates neighbouring chunks in Vanilla's order (features of chunks that must
            /// become full by ticket level, then position), so trees and leaf litter at chunk
            /// borders come out as on a Vanilla server that generated the same chunks in the
            /// same order. The order depends on when players load chunks, so Vanilla itself
            /// differs between runs there. Costs a fifth to a third of the generation
            /// throughput: chunks wait for earlier neighbours. `false`: features run as soon as
            /// a chunk's neighbours are ready.
            vanilla_feature_order: bool = "vanilla-feature-order", Performance, vanilla = true,
                paper = false, spigot = false, performance = false;
            /// Keeps the chunks around the world spawn loaded, below full (they do not tick
            /// and hold no live entities), and loads or generates them from the start, so the
            /// first players appear at once. Costs the memory of 81 chunks. `false` (the
            /// `vanilla` and `technical` profiles): the spawn area loads when a player joins,
            /// like Vanilla, so new terrain there is generated in Vanilla's order.
            warm_spawn: bool = "warm-spawn", Performance, vanilla = false, paper = true,
                spigot = true, performance = true;
            /// Compresses a chunk packet again at this libdeflate level (1 to 12) once a
            /// second player loads the chunk, in the background: the first players get it at
            /// the fast network level, later ones about a tenth fewer bytes. 0 = off.
            packet_recompression: u8 = "packet-recompression", Performance, range = [0, 12],
                vanilla = 11;
            /// Keeps loaded chunks that do not tick (the border rings of the view, everything
            /// outside the simulation distance) packed after `cold-after` seconds: "lz4" or
            /// "zstd" (smaller, a little slower to unpack). A packed chunk is unpacked when it
            /// is read again, which costs some microseconds once, for example when a player
            /// walks towards it. Players notice nothing. "off" keeps every chunk unpacked.
            cold_packing: ColdChunks = "cold-packing", Performance, restart = true,
                vanilla = ColdChunks::Off,
                paper = ColdChunks::Lz4, performance = ColdChunks::Zstd;
            /// Seconds a chunk must not tick before it is packed (`cold-packing`).
            cold_after: u16 = "cold-after", Performance, range = [1, 3600], restart = true,
                vanilla = 30,
                performance = 10;
        }
        /// Tile region mode: one world on several cores. The world is cut into fixed square
        /// tiles; the tiles' natural mob spawning and random ticks are worked out in parallel
        /// on the world as it is at the start of the phase, each tile with its own random
        /// numbers, and then applied tile by tile. Helps when players are spread out (every
        /// player loads own chunks); a crowd in one place lies in one tile and gains nothing.
        /// The result is deterministic: it does not depend on the number of threads.
        /// Deviations (see `docs/architecture/region-threading.md`): random ticks, spawn
        /// attempts and the shuffled chunk order draw from a random stream per tile and tick
        /// instead of the world's one stream (same rates, other positions than a seeded
        /// Vanilla run); tiles tick in tile order instead of the world's chunk order; a tile
        /// does not see the mobs other tiles spawn in the same tick, so a player's mob cap can
        /// be exceeded by one tick's spawns at a tile border; thunder and inhabited time of a
        /// tile's chunks run after its spawn attempts. While all ticking chunks lie in one
        /// tile or are fewer than 512, the world ticks in Vanilla's exact order.
        region_threading: RegionThreadingRules = "performance.region-threading" {
            /// Turns the tile region mode on: natural mob spawning and random ticks of a world
            /// are worked out per tile (a fixed square of chunks) on several cores. Faster when
            /// players are spread out; no gain for a crowd in one place. Deviation: these
            /// phases draw their random numbers per tile, so a seeded world differs from
            /// Vanilla (same rates), and a player's mob cap can be exceeded by one tick's
            /// spawns at a tile border. On in the performance profile; `false` keeps Vanilla's
            /// exact serial order at no cost.
            enabled: bool = "enabled", Performance, vanilla = false, performance = true;
            /// Edge of a tile in chunks. Smaller tiles balance better over the cores, larger
            /// ones cost less bookkeeping.
            tile_size: u8 = "tile-size", Performance, range = [8, 32], vanilla = 16;
        }
        /// World simulation: scheduled ticks, neighbour updates and light after block changes.
        /// Work over a budget waits for the next tick.
        simulation: SimulationRules = "performance.simulation" {
            /// Scheduled block ticks run per tick.
            max_block_ticks: u32 = "max-block-ticks", Performance, range = [1, 1_000_000],
                vanilla = 65536;
            /// Scheduled fluid ticks run per tick.
            max_fluid_ticks: u32 = "max-fluid-ticks", Performance, range = [1, 1_000_000],
                vanilla = 65536;
            /// Chained neighbour and shape updates of one block change before the rest is
            /// skipped; "vanilla" uses `max-chained-neighbor-updates` of server.properties.
            max_chained_neighbor_updates: VanillaOr<u32> = "max-chained-neighbor-updates",
                Performance, range = [1, 100_000_000], vanilla = VanillaOr::Vanilla;
            /// Chunks whose light is updated together after block changes, in one background
            /// job that recomputes only the cells the changes reach; the rest follows in the
            /// next job. Lower values split bursts into smaller jobs.
            max_relights_per_tick: u32 = "max-relights-per-tick", Performance,
                range = [1, 65536], vanilla = 1024;
        }
        /// Entity collisions.
        collisions: CollisionRules = "performance.collisions" {
            /// Entities a mob pushes and is pushed by per tick (`pushEntities`). Saves the push
            /// work in crowded mob pens and farms. Deviation: in a crowd of more entities only
            /// the first ones push, so crowds spread more slowly; cramming damage still counts
            /// every entity. "vanilla" pushes all.
            max_entity_collisions: VanillaOr<u32> = "max-entity-collisions", Performance,
                range = [0, 1024], vanilla = VanillaOr::Vanilla, paper = VanillaOr::Value(8),
                performance = VanillaOr::Value(8);
        }
        /// Mobs and animals: AI work per tick. The Vanilla profile keeps every mob exact.
        mobs: MobRules = "performance.mobs" {
            /// Path finding nodes all mobs of the world may visit per tick; searches over the
            /// budget fail and are retried later. 0 = unlimited (Vanilla).
            path_nodes_per_tick: u32 = "path-nodes-per-tick", Performance,
                range = [0, 10_000_000], vanilla = 0, performance = 50_000;
            /// Path searches of mobs run in parallel on the compute threads after the entities
            /// have ticked, against the world as it is then; each mob gets its path at its next
            /// tick, in the order the mobs asked. Saves most of the path finding time on the
            /// world thread with many hunting mobs. On less than two cores or with one tick
            /// thread the searches run inline as in Vanilla. The node budget counts each queued search at its node
            /// limit; nodes it did not use are added to the next tick's budget. Deviation:
            /// mobs start a new path one tick (50 ms) later, a melee attack starts when its
            /// path is there, and a path move counts as started before its search ran.
            parallel_pathfinding: bool = "parallel-pathfinding", Performance, vanilla = false,
                performance = true;
            /// Multiplies the scan interval of the sensors of brain mobs (villagers, piglins,
            /// axolotls, goats, frogs, wardens, ...): with 2 they look for players, items,
            /// food and threats every 2 or 4 seconds instead of every 1 or 2. Deviation: brain
            /// mobs notice things up to a second later. 1 = Vanilla.
            sensor_interval_scale: u8 = "sensor-interval-scale", Performance, range = [1, 8],
                vanilla = 1, performance = 2;
            /// Villagers that cannot walk away (no free space next to them, e.g. a 1 × 1 cell
            /// of a trading hall, or riding) skip their AI. They still trade, restock at an
            /// adjacent job site during work time, let gossip decay, age and fall. The value is
            /// the interval in ticks of the check whether a villager is trapped; a villager
            /// that is hurt or stands in a raid thinks again at once. Deviation: trapped
            /// villagers do not look at players, sleep, socialise, panic or call iron golems
            /// (iron golem farms with trapped villagers stop working). "disabled" = Vanilla.
            villager_lobotomy: DisabledOr<u16> = "villager-lobotomy", Performance,
                range = [1, 6000], vanilla = DisabledOr::Disabled,
                performance = DisabledOr::Value(100);
        }
        /// Activation range: mobs farther from every player than their group's range (in
        /// blocks on the X and Z axes, at any height; spectators do not count) are inactive.
        /// An inactive mob gets a full tick only every 20th tick; in between it only ages
        /// (babies grow up and breeding cooldowns end in time). Saves most of the mob tick on
        /// servers with many mobs away from players. Deviation: inactive mobs move,
        /// path-find and breed at about 1/20 of Vanilla's speed. Mobs stay active while
        /// they are new (10 seconds), leashed, burning, hurt, in water, falling, riding or
        /// ridden, have a target, were attacked recently or are in love, and villagers while
        /// they panic or work (see below). Bosses always tick. 0 = the group always ticks
        /// (Vanilla); at most 128.
        activation: ActivationRules = "performance.activation-range" {
            /// Range of animals (`creature` and `ambient` mobs: cows, sheep, bats, ...).
            animals: u16 = "animals", Performance, range = [0, 128], vanilla = 0,
                paper = 32, spigot = 32, performance = 32;
            /// Range of monsters (`monster` mobs that are no raiders or flyers).
            monsters: u16 = "monsters", Performance, range = [0, 128], vanilla = 0,
                paper = 32, spigot = 32, performance = 32;
            /// Range of raiders (pillagers, vindicators, evokers, illusioners, witches and ravagers).
            raiders: u16 = "raiders", Performance, range = [0, 128], vanilla = 0,
                paper = 64, spigot = 48, performance = 64;
            /// Range of the other mobs (golems, armor stands, ...).
            misc: u16 = "misc", Performance, range = [0, 128], vanilla = 0,
                paper = 16, spigot = 16, performance = 16;
            /// Range of water mobs (fish, squid, dolphins, axolotls, ...).
            water: u16 = "water", Performance, range = [0, 128], vanilla = 0,
                paper = 16, spigot = 16, performance = 16;
            /// Range of villagers and wandering traders.
            villagers: u16 = "villagers", Performance, range = [0, 128], vanilla = 0,
                paper = 32, spigot = 32, performance = 32;
            /// Range of flying monsters (ghasts, phantoms, blazes, vexes).
            flying: u16 = "flying", Performance, range = [0, 128], vanilla = 0,
                paper = 32, spigot = 32, performance = 32;
            /// Ticks an inactive villager must have been inactive before it becomes active
            /// while it works at its job site, so workstations keep restocking trades; 0 =
            /// never.
            villagers_work_immunity_after: u16 = "villagers-work-immunity-after", Performance,
                range = [0, 12000], vanilla = 0, paper = 100, spigot = 100, performance = 100;
            /// Ticks a working villager then stays active.
            villagers_work_immunity_for: u16 = "villagers-work-immunity-for", Performance,
                range = [0, 12000], vanilla = 0, paper = 20, spigot = 20, performance = 20;
            /// Panicking villagers stay active (they flee and alarm the village, which spawns
            /// iron golems).
            villagers_active_for_panic: bool = "villagers-active-for-panic", Performance,
                vanilla = false, paper = true, spigot = true, performance = true;
            /// Ticks between the goal and target selector runs of an inactive mob between its
            /// full ticks: it notices targets, food and partners sooner, but does not move
            /// before its next full tick. Lower values cost more. "disabled": inactive mobs
            /// choose goals only in their full ticks (cheapest).
            inactive_mob_goal_selector_throttle: DisabledOr<u32> =
                "inactive-mob-goal-selector-throttle", Performance, range = [1, 20],
                vanilla = DisabledOr::Disabled, paper = DisabledOr::Value(10),
                performance = DisabledOr::Disabled;
        }
        /// Dynamic activation: active mobs farther from the nearest player than
        /// `start-distance` choose goals and run their brain only every
        /// `clamp(distance² >> distance-shift, 1, max-interval)` ticks. Movement, physics,
        /// collisions, ageing and damage still run every tick, and the immunities of the
        /// activation range apply (new, leashed, burning, hurt, in water, falling, riding,
        /// with a target, attacked, in love, panicking or working villagers). Bosses always
        /// think. With the performance values a mob 16 blocks away thinks every tick, at 24
        /// blocks every 2nd, at 32 every 4th and from 72 every 20th. Deviation: mobs away
        /// from players react a few ticks later.
        dynamic_activation: DynamicActivationRules = "performance.activation-range.dynamic" {
            /// Blocks from the nearest player within which mobs always think; "disabled"
            /// turns dynamic activation off (Vanilla).
            start_distance: DisabledOr<u16> = "start-distance", Performance, range = [0, 128],
                vanilla = DisabledOr::Disabled, performance = DisabledOr::Value(12);
            /// Most ticks between two thinking ticks of a mob.
            max_interval: u8 = "max-interval", Performance, range = [1, 100], vanilla = 20;
            /// The squared distance is shifted right by this to give the interval: higher
            /// values throttle less.
            distance_shift: u8 = "distance-shift", Performance, range = [0, 16], vanilla = 8;
        }
        /// Wake-up plan of the activation range: mobs of a group that were inactive for
        /// `<group>-every` ticks tick fully for `<group>-for` ticks, so breeders, villages and
        /// far mobs still progress a little. About one mob per group and tick is woken up,
        /// at most `<group>-max-per-tick` in one tick after ticks without any. A max of 0
        /// wakes none.
        wake_up: WakeUpRules = "performance.activation-range.wake-up-inactive" {
            /// Animals woken up per tick at most.
            animals_max_per_tick: u16 = "animals-max-per-tick", Performance, range = [0, 1000],
                vanilla = 0, paper = 4, spigot = 4, performance = 4;
            /// Ticks animals must have been inactive before they may be woken up.
            animals_every: u32 = "animals-every", Performance, range = [1, 1_728_000],
                vanilla = 1200;
            /// Ticks woken up animals stay active.
            animals_for: u16 = "animals-for", Performance, range = [1, 12000], vanilla = 100;
            /// Villagers woken up per tick at most.
            villagers_max_per_tick: u16 = "villagers-max-per-tick", Performance, range = [0, 1000],
                vanilla = 0, paper = 4, spigot = 4, performance = 4;
            /// Ticks villagers must have been inactive before they may be woken up.
            villagers_every: u32 = "villagers-every", Performance, range = [1, 1_728_000],
                vanilla = 600;
            /// Ticks woken up villagers stay active.
            villagers_for: u16 = "villagers-for", Performance, range = [1, 12000], vanilla = 100;
            /// Monsters woken up per tick at most.
            monsters_max_per_tick: u16 = "monsters-max-per-tick", Performance, range = [0, 1000],
                vanilla = 0, paper = 8, spigot = 8, performance = 8;
            /// Ticks monsters must have been inactive before they may be woken up.
            monsters_every: u32 = "monsters-every", Performance, range = [1, 1_728_000],
                vanilla = 400;
            /// Ticks woken up monsters stay active.
            monsters_for: u16 = "monsters-for", Performance, range = [1, 12000], vanilla = 100;
            /// Flying woken up per tick at most.
            flying_max_per_tick: u16 = "flying-max-per-tick", Performance, range = [0, 1000],
                vanilla = 0, paper = 8, spigot = 8, performance = 8;
            /// Ticks flying must have been inactive before they may be woken up.
            flying_every: u32 = "flying-every", Performance, range = [1, 1_728_000],
                vanilla = 200;
            /// Ticks woken up flying stay active.
            flying_for: u16 = "flying-for", Performance, range = [1, 12000], vanilla = 100;
        }
        /// Item entities (dropped items).
        items: ItemRules = "performance.items" {
            /// Ticks an item lies on the ground before it despawns. Lower values keep fewer
            /// item entities around on busy servers.
            despawn_ticks: u16 = "despawn-ticks", Performance, range = [20, 32766],
                vanilla = 6000;
            /// Horizontal radius in blocks within which equal item stacks merge into one entity
            /// (vertically the radius minus 0.5). Fewer item entities to tick, track and send
            /// near farms and mob grinders. Deviation: with more than Vanilla's 0.5, items
            /// lying apart jump together into one stack.
            merge_radius: f64 = "merge-radius", Performance, range = [0.5, 16.0],
                vanilla = 0.5, performance = 2.5;
            /// Radius in blocks within which experience orbs of the same value merge (Vanilla's
            /// scan every 20 ticks). Fewer orb entities after mob grinders. Deviation: with more
            /// than Vanilla's 0.5, orbs lying apart merge and fly to the player as one.
            xp_merge_radius: f64 = "xp-merge-radius", Performance, range = [0.5, 16.0],
                vanilla = 0.5, performance = 3.0;
            /// Ticks an arrow stuck in a block stays before it despawns. Fewer arrow entities on
            /// PvP servers and around skeletons. Deviation: arrows vanish earlier than
            /// Vanilla's 60 seconds.
            arrow_despawn_ticks: u16 = "arrow-despawn-ticks", Performance, range = [20, 1200],
                vanilla = 1200, performance = 300;
            /// Items lying still on the ground (not moving, not burning, not in a fluid) run
            /// their movement, fluid and fire checks only every this many ticks; in between
            /// they only age, so they despawn and can be picked up at Vanilla's times, and
            /// merging keeps Vanilla's rhythm. Deviation: an item falls up to this many ticks
            /// late when the block below it goes, and notices fire or lava that late. 1 =
            /// Vanilla.
            idle_interval: u8 = "idle-interval", Performance, range = [1, 20], vanilla = 1,
                performance = 4;
        }
        /// Natural mob spawning and despawning (`NaturalSpawner`). Values per category
        /// replace Vanilla's mob caps (per 17 × 17 chunks around players, also per player).
        spawning: SpawningRules = "performance.spawning" {
            /// Ticks between natural spawn rounds of monsters (Vanilla 1). Saves spawn attempts,
            /// which cost a lot with many players. Deviation: the cap refills more slowly after
            /// monsters die (mob farms produce less).
            monster_interval: u16 = "monster-interval", Performance, range = [1, 24000],
                vanilla = 1, performance = 2;
            /// Ticks between natural spawn rounds of animals (`creature`, Vanilla 400).
            creature_interval: u16 = "creature-interval", Performance, range = [1, 24000],
                vanilla = 400;
            /// Ticks between natural spawn rounds of bats (`ambient`, Vanilla 1). Most attempts
            /// fail (bats need dark caves), so they cost a lot; bats come back more slowly.
            ambient_interval: u16 = "ambient-interval", Performance, range = [1, 24000],
                vanilla = 1, performance = 20;
            /// Ticks between natural spawn rounds of axolotls (Vanilla 1).
            axolotls_interval: u16 = "axolotls-interval", Performance, range = [1, 24000],
                vanilla = 1, performance = 20;
            /// Ticks between natural spawn rounds of glow squids (`underground_water_creature`,
            /// Vanilla 1).
            underground_water_creature_interval: u16 = "underground-water-creature-interval",
                Performance, range = [1, 24000], vanilla = 1, performance = 20;
            /// Ticks between natural spawn rounds of squids and dolphins (`water_creature`,
            /// Vanilla 1).
            water_creature_interval: u16 = "water-creature-interval", Performance,
                range = [1, 24000], vanilla = 1, performance = 10;
            /// Ticks between natural spawn rounds of fish (`water_ambient`, Vanilla 1).
            water_ambient_interval: u16 = "water-ambient-interval", Performance,
                range = [1, 24000], vanilla = 1, performance = 10;
            /// Mob cap of monsters (Vanilla 70). Fewer mobs to tick; fewer monsters at night.
            monster_cap: VanillaOr<u16> = "monster-cap", Gameplay, range = [0, 1000],
                vanilla = VanillaOr::Vanilla, performance = VanillaOr::Value(50);
            /// Mob cap of animals (`creature`, Vanilla 10).
            creature_cap: VanillaOr<u16> = "creature-cap", Gameplay, range = [0, 1000],
                vanilla = VanillaOr::Vanilla;
            /// Mob cap of bats (`ambient`, Vanilla 15).
            ambient_cap: VanillaOr<u16> = "ambient-cap", Gameplay, range = [0, 1000],
                vanilla = VanillaOr::Vanilla, performance = VanillaOr::Value(5);
            /// Mob cap of axolotls (Vanilla 5).
            axolotls_cap: VanillaOr<u16> = "axolotls-cap", Gameplay, range = [0, 1000],
                vanilla = VanillaOr::Vanilla;
            /// Mob cap of glow squids (`underground_water_creature`, Vanilla 5).
            underground_water_creature_cap: VanillaOr<u16> = "underground-water-creature-cap",
                Gameplay, range = [0, 1000], vanilla = VanillaOr::Vanilla;
            /// Mob cap of squids and dolphins (`water_creature`, Vanilla 5).
            water_creature_cap: VanillaOr<u16> = "water-creature-cap", Gameplay,
                range = [0, 1000], vanilla = VanillaOr::Vanilla;
            /// Mob cap of fish (`water_ambient`, Vanilla 20).
            water_ambient_cap: VanillaOr<u16> = "water-ambient-cap", Gameplay,
                range = [0, 1000], vanilla = VanillaOr::Vanilla, performance = VanillaOr::Value(10);
            /// Players moving faster than this many blocks per second (horizontally, averaged
            /// over about a second; teleports do not count) do not make the chunks around
            /// them spawn mobs naturally, so fast flight (elytra, creative flight, boats on
            /// ice) does not pay for spawn attempts in chunks the player leaves again within
            /// moments. The animals of newly generated chunks still appear. Deviation: no
            /// natural spawns (and no thunder and inhabited time) in chunks near only fast
            /// players; spawning resumes about 10 seconds after the player slowed down (short
            /// waits and turns keep a flyer fast). "disabled" = Vanilla.
            fast_player_speed: DisabledOr<u16> = "fast-player-speed", Performance,
                range = [1, 1000], vanilla = DisabledOr::Disabled,
                paper = DisabledOr::Value(16), performance = DisabledOr::Value(16);
            /// Blocks from the nearest player beyond which a mob that may despawn is removed at
            /// once, and beyond which no mob spawns (Vanilla 128, fish 64). Fewer far mobs to
            /// tick. Deviation: mobs disappear closer to players.
            hard_despawn_range: VanillaOr<u16> = "hard-despawn-range", Gameplay,
                range = [8, 512], vanilla = VanillaOr::Vanilla, performance = VanillaOr::Value(96);
            /// Blocks from the nearest player beyond which an idle mob may despawn by chance
            /// (Vanilla 32).
            soft_despawn_range: VanillaOr<u16> = "soft-despawn-range", Gameplay,
                range = [8, 512], vanilla = VanillaOr::Vanilla;
        }
        /// Explosions.
        explosions: ExplosionRules = "performance.explosions" {
            /// Primed TNT entities ticked per world tick; the rest wait (their fuse pauses)
            /// until a later tick. Keeps huge TNT chains from stalling the server. Deviation:
            /// above the limit, TNT explodes later than in Vanilla.
            max_tnt_per_tick: DisabledOr<u32> = "max-tnt-per-tick", Limit, range = [1, 100_000],
                vanilla = DisabledOr::Disabled, paper = DisabledOr::Value(100),
                spigot = DisabledOr::Value(100), performance = DisabledOr::Value(100);
            /// The explosions of one tick share the exposure of the entities they hit (the
            /// share of rays from an entity's box to the centre that no block stops, for damage
            /// and knockback) when centre and box are the same, as with many TNT exploding at
            /// one spot in TNT cannons. Deviation: a later explosion of the tick ignores the
            /// blocks an earlier one destroyed in between, so TNT cannons fly differently.
            exposure_cache: bool = "exposure-cache", Performance, vanilla = false,
                performance = true;
        }
        /// Overload regulator: while a world tick takes longer than `tick-millis` (smoothed),
        /// the world sheds load one level at a time, at most one level every `step-seconds`:
        /// the players' chunk load rate divided by `load-rate-divisor`, then natural spawn
        /// rounds `spawn-interval-scale` times rarer (`performance.spawning.*-interval`), then
        /// no wake-ups of inactive mobs (`performance.activation-range.wake-up-inactive`), then
        /// the path finding budget
        /// (`performance.mobs.path-nodes-per-tick`, when limited) divided by
        /// `path-budget-divisor`, then the simulation distance one chunk lower per level down
        /// to `min-simulation-distance`. Once ticks take less than `recover-percent` of
        /// `tick-millis`, it gives the levels back in reverse order, one every two
        /// `step-seconds`. Changes are logged and reach plugins as `WORLD_OVERLOAD`. Without
        /// overload it costs one comparison per tick. "disabled": an overloaded world slows
        /// down like Vanilla.
        overload: OverloadRules = "performance.overload" {
            /// Smoothed world tick time in milliseconds above which the regulator sheds load.
            tick_millis: DisabledOr<u32> = "tick-millis", Performance, range = [1, 1000],
                vanilla = DisabledOr::Disabled, performance = DisabledOr::Value(45);
            /// Share of `tick-millis` in percent below which the regulator gives load back.
            recover_percent: u8 = "recover-percent", Performance, range = [10, 95],
                vanilla = 70;
            /// Seconds between two levels of the regulator.
            step_seconds: u16 = "step-seconds", Performance, range = [1, 600], vanilla = 5;
            /// Divisor of the players' chunk load rate (`performance.chunks.player-max-load-rate`,
            /// when limited) under overload, the first step: new chunks are loaded and
            /// generated more slowly; 1 = no step.
            load_rate_divisor: u16 = "load-rate-divisor", Performance, range = [1, 100],
                vanilla = 2;
            /// Factor on the natural spawn intervals under overload; 1 = no step.
            spawn_interval_scale: u16 = "spawn-interval-scale", Performance, range = [1, 100],
                vanilla = 4;
            /// Under overload, inactive mobs are not woken up; false = no step.
            pause_wake_ups: bool = "pause-wake-ups", Performance, vanilla = true;
            /// Divisor of the path finding budget under overload; 1 = no step.
            path_budget_divisor: u16 = "path-budget-divisor", Performance, range = [1, 100],
                vanilla = 2;
            /// Lowest simulation distance the regulator steps down to; "disabled" keeps it.
            min_simulation_distance: DisabledOr<u8> = "min-simulation-distance", Performance,
                range = [2, 32], vanilla = DisabledOr::Value(5);
            /// Share of the memory limit (`performance.budget.memory`, or the container's) in
            /// percent above which the server's resident memory lowers the view distance one
            /// chunk every `step-seconds`, down to `min-view-distance`; below this share minus
            /// 10 it gives the chunks back one every two `step-seconds`. Checked once a second,
            /// only with a memory limit. "disabled": the view distance never changes.
            memory_percent: DisabledOr<u8> = "memory-percent", Performance, range = [20, 100],
                vanilla = DisabledOr::Disabled, performance = DisabledOr::Value(85);
            /// Lowest view distance memory pressure steps down to (`memory-percent`).
            min_view_distance: u8 = "min-view-distance", Performance, range = [2, 32],
                vanilla = 6;
        }
        /// Hoppers.
        hoppers: HopperRules = "performance.hoppers" {
            /// Ticks a hopper waits after it moved an item (Vanilla 8). Higher values move items
            /// more slowly.
            transfer_cooldown: u8 = "transfer-cooldown", Gameplay, range = [1, 64],
                vanilla = 8;
            /// Ticks a hopper waits after it found nothing to move (Vanilla 1: it tries every
            /// tick). Saves the container and item lookups of idle hoppers. Deviation: a hopper
            /// notices new items up to this many ticks later; item sorters and clocks built on
            /// hopper timing run differently.
            check_cooldown: u8 = "check-cooldown", Performance, range = [1, 64],
                vanilla = 1, performance = 4;
        }
        /// Server-side checks of block breaking.
        digging: DiggingRules = "anticheat.digging" {
            /// Validates "stop digging" against the server's own break progress: the time since
            /// the player started digging, the tool, Haste and Mining Fatigue, being in water and
            /// on the ground. Vanilla breaks a block whose progress falls short on the next tick
            /// once the player has been online for a while (it takes the start tick as the time
            /// spent), so a client that starts and at once stops digging breaks any block. On, a
            /// stop with too little progress waits for the progress to complete like a legit
            /// dig with latency and is rejected (the block is sent again, nothing drops) when it
            /// does not complete within the dig time seen so far plus one second. Instant
            /// mining, creative and normal digging with lag are not affected.
            fast_break_check: bool = "fast-break-check", Fix, vanilla = false, paper = true,
                spigot = true, performance = true;
        }
        /// Anti-Xray: ores and other hidden blocks that touch no transparent block are kept from
        /// clients, so x-ray clients and texture packs cannot find them. Chunk packets stay
        /// shared by every player of the world; blocks around a changed block are sent with
        /// their real state.
        anti_xray: AntiXrayRules = "anticheat.anti-xray" {
            /// "disabled" sends the real blocks (Vanilla). "hide" sends hidden blocks as the
            /// dimension's base stone (deepslate below y 0, netherrack, end stone). "obfuscate"
            /// sends hidden and replacement blocks as random hidden blocks (bigger chunk packets).
            engine_mode: AntiXrayMode = "engine-mode", Limit, vanilla = AntiXrayMode::Disabled,
                paper = AntiXrayMode::Hide;
            /// Blocks that are hidden (block ids).
            hidden_blocks: Vec<String> = "hidden-blocks", Limit,
                vanilla = anti_xray_hidden_blocks();
            /// Blocks that "obfuscate" also replaces with random hidden blocks (block ids).
            replacement_blocks: Vec<String> = "replacement-blocks", Limit,
                vanilla = anti_xray_replacement_blocks();
            /// Blocks at and above this height are always sent as they are.
            max_block_height: i32 = "max-block-height", Limit, range = [-2048, 2048],
                vanilla = 64;
            /// Distance in blocks around a changed block (mined, exploded, moved) within which
            /// hidden blocks are sent with their real state.
            update_radius: u8 = "update-radius", Limit, range = [1, 4], vanilla = 2;
        }
    }
}

/// Default of `anticheat.anti-xray.hidden-blocks`: ores, raw ore blocks and blocks that mark
/// dungeons, mineshafts and strongholds, in all three dimensions.
fn anti_xray_hidden_blocks() -> Vec<String> {
    [
        "coal_ore",
        "deepslate_coal_ore",
        "copper_ore",
        "deepslate_copper_ore",
        "raw_copper_block",
        "iron_ore",
        "deepslate_iron_ore",
        "raw_iron_block",
        "gold_ore",
        "deepslate_gold_ore",
        "redstone_ore",
        "deepslate_redstone_ore",
        "lapis_ore",
        "deepslate_lapis_ore",
        "diamond_ore",
        "deepslate_diamond_ore",
        "emerald_ore",
        "deepslate_emerald_ore",
        "nether_gold_ore",
        "nether_quartz_ore",
        "ancient_debris",
        "mossy_cobblestone",
        "obsidian",
        "clay",
        "chest",
        "ender_chest",
    ]
    .map(|id| format!("minecraft:{id}"))
    .to_vec()
}

/// Default of `anticheat.anti-xray.replacement-blocks`: the common blocks around hidden ones.
fn anti_xray_replacement_blocks() -> Vec<String> {
    [
        "stone",
        "deepslate",
        "oak_planks",
        "netherrack",
        "end_stone",
    ]
    .map(|id| format!("minecraft:{id}"))
    .to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Profile, RuleSet};

    /// Only `performance` (and `crowd`, which builds on it) gives up the tick-exact redstone
    /// wire: `paper` and `spigot` follow their servers' defaults, `technical` needs Vanilla's
    /// update order.
    #[test]
    fn redstone_wire_by_profile() {
        for profile in Profile::ALL {
            let expected = if matches!(profile, Profile::Performance | Profile::Crowd) {
                RedstoneImplementation::AlternateCurrent
            } else {
                RedstoneImplementation::Vanilla
            };
            let rules = ServerRules::for_profile(profile);
            assert_eq!(rules.redstone.implementation, expected, "{profile}");
        }
    }

    /// Named plugin generators: parsed into the registered name and the id, and malformed
    /// values refused when the configuration is read.
    #[test]
    fn plugin_generators_are_parsed_and_checked() {
        use crate::{Config, EnvOverrides, ServerProperties, plugin_generator};
        assert_eq!(
            plugin_generator("plugin:terra:overworld"),
            Some(Ok(("terra", "overworld")))
        );
        assert_eq!(plugin_generator("plugin:terra"), Some(Ok(("terra", ""))));
        assert_eq!(
            plugin_generator("bukkit:VoidGen:x"),
            Some(Ok(("bukkit", "VoidGen:x")))
        );
        assert!(matches!(plugin_generator("plugin:"), Some(Err(_))));
        assert!(matches!(plugin_generator("plugin:a/b"), Some(Err(_))));
        assert!(matches!(plugin_generator("bukkit::x"), Some(Err(_))));
        assert_eq!(plugin_generator("minecraft:overworld"), None);
        let config = |text: &str| {
            Config::from_parts(
                ServerProperties::default(),
                text.parse().unwrap(),
                &EnvOverrides::from_vars([]),
            )
        };
        let ok =
            config("[worlds.\"minecraft:overworld\".generation]\ngenerator = \"plugin:terra\"\n")
                .unwrap();
        let rules = ok.world_rules("minecraft:overworld");
        assert_eq!(rules.generation.generator, "plugin:terra");
        assert_eq!(rules.generation.engine, GeneratorEngine::Exact);
        assert!(
            ok.world_rules("minecraft:the_nether")
                .generation
                .generator
                .is_empty()
        );
        assert!(config("[generation]\ngenerator = \"flat\"\n").is_err());
        assert!(config("[generation]\nengine = \"fast\"\n").is_err());
        assert!(config("[extra-worlds.farm]\ngenerator = \"bukkit:\"\n").is_err());
        let farm = config("[extra-worlds.farm]\ngenerator = \"bukkit:Iris:x\"\n").unwrap();
        assert_eq!(farm.extra_worlds[0].generator, "bukkit:Iris:x");
    }

    /// `performance` builds on `paper`: a rule without a `performance` value takes the `paper`
    /// value, then the `vanilla` one; its own values win.
    #[test]
    fn performance_falls_back_to_paper() {
        let (vanilla, paper, performance) = (
            WorldRules::for_profile(Profile::Vanilla),
            WorldRules::for_profile(Profile::Paper),
            WorldRules::for_profile(Profile::Performance),
        );
        // Only `paper` sets these.
        assert!(vanilla.exploits.tnt_duplication);
        assert!(!paper.exploits.tnt_duplication);
        assert_eq!(performance.exploits, paper.exploits);
        assert_eq!(performance.anti_xray.engine_mode, AntiXrayMode::Hide);
        assert!(
            ServerRules::for_profile(Profile::Performance)
                .commands
                .bukkit_commands
        );
        // Neither sets it: `vanilla`.
        assert_eq!(
            performance.spawning.creature_interval,
            vanilla.spawning.creature_interval
        );
        // `performance` sets its own.
        assert_eq!(paper.spawning.monster_cap, VanillaOr::Vanilla);
        assert_eq!(performance.spawning.monster_cap, VanillaOr::Value(50));
        assert!(!paper.region_threading.enabled && performance.region_threading.enabled);
        // `crowd` builds on `performance`, so on `paper` as well.
        let crowd = WorldRules::for_profile(Profile::Crowd);
        assert_eq!(crowd.exploits, paper.exploits);
        assert_eq!(crowd.spawning, performance.spawning);
        assert_eq!(crowd.distances, performance.distances);
    }

    /// The spawn intervals and the simulation distance deviate only in `performance`.
    #[test]
    fn spawn_intervals_and_simulation_distance_by_profile() {
        for profile in [Profile::Vanilla, Profile::Paper] {
            let rules = WorldRules::for_profile(profile);
            let s = &rules.spawning;
            assert_eq!(
                [
                    s.monster_interval,
                    s.creature_interval,
                    s.ambient_interval,
                    s.axolotls_interval,
                    s.underground_water_creature_interval,
                    s.water_creature_interval,
                    s.water_ambient_interval,
                ],
                [1, 400, 1, 1, 1, 1, 1],
                "{profile}"
            );
            assert_eq!(rules.distances.simulation_distance, VanillaOr::Vanilla);
        }
        let rules = WorldRules::for_profile(Profile::Performance);
        assert_eq!(rules.spawning.ambient_interval, 20);
        assert_eq!(rules.spawning.water_ambient_interval, 10);
        assert_eq!(rules.distances.simulation_distance, VanillaOr::Value(8));
    }
}
