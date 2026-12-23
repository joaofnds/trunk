import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import net from "node:net";
import { join } from "node:path";
import { createInterface } from "node:readline";
import tls from "node:tls";
import { writeAccounts } from "./accounts.js";
import { isRunning } from "./processes.js";
import { waitFor } from "./wait.js";

/** The secret Turn On writes for each other machine's listener, which Serve puts
 *  in front of every path it forwards there. */
const SECRET = "0123456789abcdef0123456789abcdef";

/** Who Tailscale Serve on another machine says a connection from this one comes
 *  from: the login that machine is signed in with, another login, or no login at
 *  all, as for a tagged device. */
export type ReachedAs = "the owner" | "another login" | "a tagged device";

/** What a machine is made to do with the connections that reach it, from the sign
 *  it is given until it answers again. */
export type Sign =
	| "not-answering"
	| "hanging"
	| "connecting"
	| "quiet"
	| "late";

/** A connection Serve forwarded to a machine's Trunk, and whether it was made to
 *  carry nothing. */
interface Link {
	machine: string;
	secured: tls.TLSSocket;
	upstream: net.Socket;
	quiet: boolean;
}

/** One connection that reached a machine and was never answered. */
interface Unanswered {
	machine: string;
	open: boolean;
}

/** A Trunk listening on another machine, behind that machine's Serve. */
interface Listener {
	process: ChildProcess;
	port: number;
}

const SUFFIX = "tail1234.ts.net";
const OWNER = "ada@example.com";
const LOGINS: Record<ReachedAs, string | null> = {
	"the owner": OWNER,
	"another login": "eve@example.com",
	"a tagged device": null,
};
/** The id Tailscale knows each login by, and the one every tagged device shares. */
const USER_IDS: Record<ReachedAs, number> = {
	"the owner": 7,
	"another login": 8,
	"a tagged device": 9,
};
/** The machines on the tailnet besides this one, each signed in as the owner. */
const OTHER_MACHINES = ["delta", "gamma", "unreachable"];
const TAILSCALE_STAND_IN = "tests/support/tailscale-stand-in";
/** Ends each Trunk it runs once this process no longer holds its input open. */
const ATTENDED = "tests/support/while-input-stays-open";
const LOGIN_HEADER = "tailscale-user-login";
const SOURCE_HEADER = "x-forwarded-for";
/** The tailnet address of this machine, which Serve on another machine names as
 *  where a connection from it comes from. */
const THIS_MACHINES_ADDRESS = "100.64.0.1";

/**
 * The other machines on this machine's tailnet, every one of them this machine
 * too. A connection to a machine reaches a stand-in for its Tailscale Serve, which
 * holds a certificate for its name and forwards the request, with the login header
 * Serve sets, to the `trunk serve --port 0` started for that machine on its first
 * connection, under the other machine's home. The application finds all of them
 * through `TRUNK_TAILNET_AT` and trusts the certificate through `TRUNK_TAILNET_ROOT`.
 *
 * The machine named `unreachable` drops every connection during its TLS handshake,
 * as one does that is not on the tailnet, and so does any machine signed
 * `not-answering`. One signed `connecting` never finishes the handshake, as when
 * what it is sent is dropped on the way, and one signed `hanging` finishes it and
 * never answers the request. A connection either of those two takes is left open
 * until the application closes it. One signed `late` finishes the handshake and
 * holds the request until the machine answers again, then forwards it, as a
 * network delivers what it retransmits once the machine is back.
 */
export class Tailnet {
	private readonly listeners = new Map<string, Promise<Listener>>();
	private readonly started: ChildProcess[] = [];
	private readonly sessions: number[] = [];
	private readonly unanswered: Unanswered[] = [];
	private readonly sockets = new Set<net.Socket>();
	private readonly signs = new Map<string, Sign>();
	private readonly links = new Set<Link>();
	/** What forwards each request a machine signed `late` holds, by machine. */
	private readonly held = new Map<string, (() => void)[]>();
	private said = "";

	private constructor(
		private readonly directory: string,
		private readonly otherMachine: NodeJS.ProcessEnv,
		private readonly reachedAs: ReachedAs,
		private readonly certificate: tls.SecureContext,
		private readonly serve: net.Server,
	) {
		serve.on("connection", (socket) => this.take(socket));
	}

	/**
	 * Makes the tailnet's files in `directory` and starts the stand-in for Serve.
	 * `otherMachine` is the environment a Trunk on another machine runs in.
	 */
	static async start(
		directory: string,
		otherMachine: NodeJS.ProcessEnv,
		reachedAs: ReachedAs,
	): Promise<Tailnet> {
		mkdirSync(directory, { recursive: true });
		mkdirSync(String(otherMachine.HOME), { recursive: true });
		const certificate = certified(directory);
		const serve = net.createServer();
		await new Promise<void>((resolve) => serve.listen(0, "127.0.0.1", resolve));

		return new Tailnet(directory, otherMachine, reachedAs, certificate, serve);
	}

	/** What makes the application reach the machines of this tailnet. */
	viewerEnvironment(): NodeJS.ProcessEnv {
		const own = this.status("here", this.reachedAs);

		return {
			TRUNK_TAILSCALE: join(process.cwd(), TAILSCALE_STAND_IN),
			TAILSCALE_STAND_IN_STATUS: own,
			TRUNK_TAILNET_AT: `127.0.0.1:${this.port()}`,
			TRUNK_TAILNET_ROOT: join(this.directory, "root.pem"),
		};
	}

	/** The process of each session a Trunk on another machine began, running or
	 *  ended. */
	servers(): number[] {
		return [...this.sessions];
	}

	/** Ends each of those sessions still running, the way a crash does, and
	 *  returns once they have gone. */
	async endServers(): Promise<void> {
		const running = this.servers().filter(isRunning);
		for (const session of running) process.kill(session, "SIGKILL");

		await waitFor("the sessions on other machines to end", () =>
			running.some(isRunning) ? null : true,
		);
	}

	/** Has `machine` treat every connection from now on as `sign` says. A
	 *  machine signed `quiet` also stops carrying anything on each link it has,
	 *  and ends the session behind it, while the link stays open. */
	sign(machine: string, sign: Sign): void {
		this.signs.set(machine, sign);
		if (sign !== "quiet") return;

		for (const link of this.links) {
			if (link.machine !== machine) continue;
			link.quiet = true;
			link.secured.unpipe(link.upstream);
			link.upstream.unpipe(link.secured);
			link.secured.pause();
			link.upstream.destroy();
		}
	}

	/** Has `machine` answer connections again, and forward each request it
	 *  held. */
	answerAgain(machine: string): void {
		this.signs.delete(machine);
		const held = this.held.get(machine) ?? [];
		this.held.delete(machine);
		for (const forward of held) forward();
	}

	/** How many requests a machine signed `late` holds now. */
	holding(): number {
		return [...this.held.values()].reduce((sum, held) => sum + held.length, 0);
	}

	/** The number of each connection never answered, still open or closed,
	 *  counting from one. */
	neverAnswered(): number[] {
		return this.unanswered.map((_, index) => index + 1);
	}

	/** The number of each connection never answered that the application still
	 *  holds open, counting from one. */
	stillWaiting(): number[] {
		return this.unanswered.flatMap((connection, index) =>
			connection.open ? [index + 1] : [],
		);
	}

	/** The sessions still running and the connections never answered still open. */
	leftRunning(): string[] {
		return [
			...this.servers()
				.filter(isRunning)
				.map((session) => `session ${session}`),
			...this.stillWaiting().map((number) => `connection ${number}`),
		];
	}

	/** What the Trunks on other machines wrote to their error output. */
	stderr(): string {
		return this.said;
	}

	/**
	 * Ends each Trunk on another machine, which ends its sessions first, closes the
	 * stand-in for Serve and every connection it took, and returns once all are
	 * gone.
	 */
	async close(): Promise<void> {
		for (const socket of this.sockets) socket.destroy();
		this.serve.close();
		const exited = this.started.map(
			(listener) =>
				new Promise<void>((resolve) => {
					if (listener.exitCode !== null || listener.signalCode !== null)
						resolve();
					else listener.once("exit", () => resolve());
				}),
		);
		for (const listener of this.started) requireStream(listener.stdin).end();

		await Promise.all(exited);
	}

	/** Tells each Trunk on another machine to end, for a runner that is exiting. */
	kill(): void {
		for (const listener of this.started) listener.stdin?.destroy();
	}

	private port(): number {
		const address = this.serve.address();
		if (address === null || typeof address === "string")
			throw new Error("the stand-in for Serve does not listen");

		return address.port;
	}

	/** Takes a connection, as Serve does, and greets it with the certificate of the
	 *  machine it names, unless that machine is not to be reached. */
	private take(socket: net.Socket): void {
		this.sockets.add(socket);
		socket.on("close", () => this.sockets.delete(socket));
		socket.on("error", () => {});

		const secured = new tls.TLSSocket(socket, {
			isServer: true,
			SNICallback: (name, greet) => {
				const machine = name.split(".")[0];
				const sign = this.signs.get(machine);
				if (machine === "unreachable" || sign === "not-answering") {
					greet(new Error(`${machine} is not answering`));
				} else if (sign === "connecting") {
					this.neverAnswers(machine, socket);
				} else {
					greet(null, this.certificate);
				}
			},
		});
		secured.on("error", () => {});
		secured.once("secure", () => {
			const machine = secured.servername || "";
			this.forward(machine.split(".")[0], secured);
		});
	}

	/** Reads `secured` to the end of its request head and forwards the request to
	 *  the Trunk on `machine`, with the login Serve says it comes from. */
	private forward(machine: string, secured: tls.TLSSocket): void {
		const sign = this.signs.get(machine);
		if (sign === "hanging" || sign === "quiet") {
			this.neverAnswers(machine, secured);
			secured.resume();
			return;
		}
		if (sign === "late") {
			const held = this.held.get(machine) ?? [];
			held.push(() => this.forward(machine, secured));
			this.held.set(machine, held);
			return;
		}

		let head = Buffer.alloc(0);
		const reading = (chunk: Buffer) => {
			head = Buffer.concat([head, chunk]);
			const end = head.indexOf("\r\n\r\n");
			if (end < 0) return;

			secured.off("data", reading);
			secured.pause();
			const request = this.asServeForwards(head.subarray(0, end).toString());
			void this.listener(machine).then(({ port }) => {
				const upstream = net.connect(port, "127.0.0.1", () => {
					upstream.write(`${request}\r\n\r\n`);
					upstream.write(head.subarray(end + 4));
					secured.pipe(upstream);
					upstream.pipe(secured);
				});
				const link: Link = { machine, secured, upstream, quiet: false };
				this.links.add(link);
				const ends = () => {
					if (!link.quiet) secured.destroy();
				};
				upstream.on("error", ends);
				upstream.on("close", ends);
				secured.on("close", () => {
					this.links.delete(link);
					upstream.destroy();
				});
			});
		};
		secured.on("data", reading);
	}

	/** `head` with every login and source a device wrote on it taken off, the
	 *  login of the device this machine is and this machine's address put back, and
	 *  the listener's secret in front of its path, as Serve does. A tagged device
	 *  gets no login. */
	private asServeForwards(head: string): string {
		const [requestLine = "", ...headers] = head.split("\r\n");
		const [method, path, version] = requestLine.split(" ");
		const forwarded = `${method} /${SECRET}${path} ${version}`;
		const lines = [forwarded, ...headers].filter((line) => {
			const name = line.toLowerCase();
			return (
				!name.startsWith(`${LOGIN_HEADER}:`) &&
				!name.startsWith(`${SOURCE_HEADER}:`)
			);
		});
		const login = LOGINS[this.reachedAs];
		if (login !== null) lines.push(`Tailscale-User-Login: ${login}`);
		lines.push(`X-Forwarded-For: ${THIS_MACHINES_ADDRESS}`);

		return lines.join("\r\n");
	}

	private neverAnswers(machine: string, socket: net.Socket): void {
		const connection = { machine, open: true };
		this.unanswered.push(connection);
		socket.once("close", () => {
			connection.open = false;
		});
	}

	/** The Trunk listening on `machine`, started on the first connection to it. */
	private listener(machine: string): Promise<Listener> {
		const known = this.listeners.get(machine);
		if (known) return known;

		const started = this.listen(machine);
		this.listeners.set(machine, started);
		return started;
	}

	private listen(machine: string): Promise<Listener> {
		const store = String(this.otherMachine.TRUNK_DATA_DIR);
		mkdirSync(store, { recursive: true });
		writeFileSync(join(store, "sharing-secret"), SECRET, { mode: 0o600 });
		const listener = spawn(ATTENDED, [cliBinary(), "serve", "--port", "0"], {
			env: {
				...this.otherMachine,
				TRUNK_TAILSCALE: join(process.cwd(), TAILSCALE_STAND_IN),
				TAILSCALE_STAND_IN_STATUS: this.status(machine, "the owner"),
				TRUNK_ACCOUNTS: this.accounts(),
			},
			stdio: ["pipe", "pipe", "pipe"],
		});
		this.started.push(listener);
		listener.stderr?.on("data", (chunk: Buffer) => {
			this.said += chunk.toString();
		});

		return new Promise((resolve, reject) => {
			const lines = createInterface({ input: requireStream(listener.stdout) });
			lines.on("line", (line) => {
				const listening = /^listening on 127\.0\.0\.1:(\d+)$/.exec(line);
				const began = /^session (\d+) began$/.exec(line);
				if (listening)
					resolve({ process: listener, port: Number(listening[1]) });
				if (began) this.sessions.push(Number(began[1]));
			});
			listener.once("exit", (code, signal) =>
				reject(
					new Error(
						`the Trunk on ${machine} exited with code ${code}, signal ${signal}\n${this.said}`,
					),
				),
			);
		});
	}

	/** Writes the accounts every machine has, one a person signs in to, as dscl
	 *  prints them, and returns where. */
	private accounts(): string {
		const path = join(this.directory, "accounts.plist");
		writeAccounts(path, ["ada"]);

		return path;
	}

	/** Writes how `machine` stands on the tailnet, signed in as `signedIn` is, with
	 *  every other machine a Mac signed in as the owner and online, MagicDNS on
	 *  and HTTPS certificates allowed, and returns where. */
	private status(machine: string, signedIn: ReachedAs): string {
		const path = join(this.directory, `${machine}.json`);
		const login = LOGINS[signedIn];
		const user =
			login === null ? {} : { [USER_IDS[signedIn]]: { LoginName: login } };
		const tags = login === null ? { Tags: ["tag:device"] } : {};
		const peers = Object.fromEntries(
			OTHER_MACHINES.filter((other) => other !== machine).map((other) => [
				`nodekey:${other}`,
				{
					UserID: USER_IDS["the owner"],
					DNSName: `${other}.${SUFFIX}.`,
					OS: "macOS",
					Online: true,
				},
			]),
		);
		writeFileSync(
			path,
			JSON.stringify({
				BackendState: "Running",
				Self: {
					UserID: USER_IDS[signedIn],
					DNSName: `${machine}.${SUFFIX}.`,
					TailscaleIPs: [addressOf(machine)],
					CapMap: { https: null },
					...tags,
				},
				User: user,
				Peer: peers,
				CurrentTailnet: { MagicDNSSuffix: SUFFIX, MagicDNSEnabled: true },
			}),
		);

		return path;
	}
}

/** The tailnet address of `machine`, one of the other machines. */
function addressOf(machine: string): string {
	return `100.64.0.${10 + OTHER_MACHINES.indexOf(machine)}`;
}

function cliBinary(): string {
	return (
		process.env.TRUNK_CLI ?? join(process.cwd(), "src-tauri/target/debug/trunk")
	);
}

/**
 * A root made for this tailnet alone, written to `root.pem` in `directory`, and
 * the certificate it signs for every machine name on the tailnet, as Serve holds
 * one for its own. Use SHA-256 explicitly because macOS rejects the weaker
 * digest some versions of LibreSSL choose for these certificates.
 */
function certified(directory: string): tls.SecureContext {
	const at = (name: string) => join(directory, name);
	const openssl = (args: string[]) =>
		execFileSync("openssl", args, { stdio: ["ignore", "ignore", "pipe"] });
	writeFileSync(
		at("root.ext"),
		"basicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign\n",
	);
	writeFileSync(
		at("leaf.ext"),
		`subjectAltName=DNS:*.${SUFFIX}\nextendedKeyUsage=serverAuth\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\n`,
	);

	const key = (name: string) =>
		openssl([
			"ecparam",
			"-name",
			"prime256v1",
			"-genkey",
			"-noout",
			"-out",
			at(name),
		]);

	key("root.key");
	openssl([
		"req",
		"-new",
		"-key",
		at("root.key"),
		"-subj",
		"/CN=Tailnet stand-in root",
		"-out",
		at("root.csr"),
	]);
	openssl([
		"x509",
		"-req",
		"-in",
		at("root.csr"),
		"-signkey",
		at("root.key"),
		"-sha256",
		"-days",
		"1",
		"-extfile",
		at("root.ext"),
		"-out",
		at("root.pem"),
	]);
	key("leaf.key");
	openssl([
		"req",
		"-new",
		"-key",
		at("leaf.key"),
		"-subj",
		`/CN=*.${SUFFIX}`,
		"-out",
		at("leaf.csr"),
	]);
	openssl([
		"x509",
		"-req",
		"-in",
		at("leaf.csr"),
		"-CA",
		at("root.pem"),
		"-CAkey",
		at("root.key"),
		"-set_serial",
		"2",
		"-sha256",
		"-days",
		"1",
		"-extfile",
		at("leaf.ext"),
		"-out",
		at("leaf.pem"),
	]);

	return tls.createSecureContext({
		key: readFileSync(at("leaf.key")),
		cert: readFileSync(at("leaf.pem")),
	});
}

function requireStream<T>(stream: T | null): T {
	if (!stream) throw new Error("the Trunk was spawned without piped stdio");
	return stream;
}
