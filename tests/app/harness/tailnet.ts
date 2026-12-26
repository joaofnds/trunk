import { type ChildProcess, spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import net from "node:net";
import { join } from "node:path";
import { createInterface } from "node:readline";
import tls from "node:tls";
import { itemAt } from "../../../src/lib/item-at.js";
import { writeAccounts } from "./accounts.js";
import { cliBinary } from "./host-environment.js";
import { isRunning } from "./processes.js";
import {
	madeCertificate,
	TAILNET_SUFFIX,
	type TailnetCertificate,
} from "./tailnet-certificate.js";
import { waitFor } from "./wait.js";

const SECRET = "0123456789abcdef0123456789abcdef";

export type ReachedAs = "the owner" | "another login" | "a tagged device";

export type Sign =
	| "not-answering"
	| "hanging"
	| "connecting"
	| "quiet"
	| "late";

class Link {
	readonly machine: string;
	readonly #secured: tls.TLSSocket;
	readonly #upstream: net.Socket;
	#quiet = false;

	constructor(ends: {
		machine: string;
		secured: tls.TLSSocket;
		upstream: net.Socket;
	}) {
		this.machine = ends.machine;
		this.#secured = ends.secured;
		this.#upstream = ends.upstream;
	}

	goQuiet(): void {
		this.#quiet = true;
		this.#secured.unpipe(this.#upstream);
		this.#upstream.unpipe(this.#secured);
		this.#secured.pause();
		this.#upstream.destroy();
	}

	sessionOver(): void {
		if (!this.#quiet) this.#secured.destroy();
	}
}

interface Unanswered {
	readonly machine: string;
	readonly open: boolean;
}

interface Listener {
	readonly process: ChildProcess;
	readonly port: number;
}

const OWNER = "ada@example.com";
const LOGINS: Record<ReachedAs, string | null> = {
	"the owner": OWNER,
	"another login": "eve@example.com",
	"a tagged device": null,
};
const USER_IDS: Record<ReachedAs, number> = {
	"the owner": 7,
	"another login": 8,
	"a tagged device": 9,
};
const OTHER_MACHINES = ["delta", "gamma", "unreachable"];
const TAILSCALE_STAND_IN = "tests/support/tailscale-stand-in";
const ATTENDED = "tests/support/while-input-stays-open";
const LOGIN_HEADER = "tailscale-user-login";
const SOURCE_HEADER = "x-forwarded-for";
const THIS_MACHINES_ADDRESS = "100.64.0.1";

interface TailnetFiles {
	readonly directory: string;
	readonly accounts: string;
	readonly certificate: TailnetCertificate;
}

export class Tailnet {
	private readonly listeners = new Map<string, Promise<Listener>>();
	private readonly started: ChildProcess[] = [];
	private readonly sessions: number[] = [];
	private readonly unanswered: Unanswered[] = [];
	private readonly sockets = new Set<net.Socket>();
	private readonly signs = new Map<string, Sign>();
	private readonly links = new Set<Link>();
	private readonly held = new Map<string, (() => void)[]>();
	private said = "";

	private constructor(
		private readonly files: TailnetFiles,
		private readonly otherMachine: NodeJS.ProcessEnv,
		private readonly reachedAs: ReachedAs,
		private readonly serve: net.Server,
	) {
		serve.on("connection", (socket) => this.take(socket));
	}

	static async start(
		directory: string,
		otherMachine: NodeJS.ProcessEnv,
		reachedAs: ReachedAs,
	): Promise<Tailnet> {
		mkdirSync(directory, { recursive: true });
		mkdirSync(String(otherMachine.HOME), { recursive: true });
		const accounts = arrangeSharing(directory, otherMachine);
		const certificate = madeCertificate();
		const serve = net.createServer();
		await new Promise<void>((resolve) => serve.listen(0, "127.0.0.1", resolve));

		return new Tailnet(
			{ directory, accounts, certificate },
			otherMachine,
			reachedAs,
			serve,
		);
	}

	viewerEnvironment(): NodeJS.ProcessEnv {
		const own = this.status("here", this.reachedAs);

		return {
			TRUNK_TAILSCALE: join(process.cwd(), TAILSCALE_STAND_IN),
			TAILSCALE_STAND_IN_STATUS: own,
			TRUNK_TAILNET_AT: `127.0.0.1:${this.port()}`,
			TRUNK_TAILNET_ROOT: this.files.certificate.root,
		};
	}

	servers(): number[] {
		return Array.from(this.sessions);
	}

	async endServers(): Promise<void> {
		const running = this.servers().filter(isRunning);
		for (const session of running) process.kill(session, "SIGKILL");

		await waitFor("the sessions on other machines to end", () =>
			running.some(isRunning) ? null : true,
		);
	}

	sign(machine: string, sign: Sign): void {
		this.signs.set(machine, sign);
		if (sign !== "quiet") return;

		for (const link of this.links) {
			if (link.machine === machine) link.goQuiet();
		}
	}

	answerAgain(machine: string): void {
		this.signs.delete(machine);
		const held = this.held.get(machine) ?? [];
		this.held.delete(machine);
		for (const forward of held) forward();
	}

	holding(): number {
		return Array.from(this.held.values()).reduce(
			(sum, held) => sum + held.length,
			0,
		);
	}

	neverAnswered(): number[] {
		return this.unanswered.map((_, index) => index + 1);
	}

	stillWaiting(): number[] {
		return this.unanswered.flatMap((connection, index) =>
			connection.open ? [index + 1] : [],
		);
	}

	leftRunning(): string[] {
		return [
			...this.servers()
				.filter(isRunning)
				.map((session) => `session ${session}`),
			...this.stillWaiting().map((number) => `connection ${number}`),
		];
	}

	stderr(): string {
		return this.said;
	}

	async close(): Promise<void> {
		for (const socket of this.sockets) socket.destroy();
		this.serve.close();
		const exited = this.started.map(
			(listener) =>
				new Promise<void>((resolve) => {
					if (listener.exitCode !== null || listener.signalCode !== null) {
						resolve();
					} else {
						listener.once("exit", () => resolve());
					}
				}),
		);
		for (const listener of this.started) requireStream(listener.stdin).end();

		await Promise.all(exited);
	}

	kill(): void {
		for (const listener of this.started) listener.stdin?.destroy();
	}

	private port(): number {
		const address = this.serve.address();
		if (address === null || typeof address === "string") {
			throw new Error("the stand-in for Serve does not listen");
		}

		return address.port;
	}

	private take(socket: net.Socket): void {
		this.sockets.add(socket);
		socket.on("close", () => this.sockets.delete(socket));
		socket.on("error", () => {});

		const secured = new tls.TLSSocket(socket, {
			isServer: true,
			SNICallback: (name, greet) => {
				const machine = machineIn(name);
				const sign = this.signs.get(machine);
				if (machine === "unreachable" || sign === "not-answering") {
					greet(new Error(`${machine} is not answering`));
				} else if (sign === "connecting") {
					this.neverAnswers(machine, socket);
				} else {
					greet(null, this.files.certificate.served);
				}
			},
		});
		secured.on("error", () => {});
		secured.once("secure", () => {
			this.forward(machineIn(secured.servername || ""), secured);
		});
	}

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
				const link = new Link({ machine, secured, upstream });
				this.links.add(link);
				upstream.on("error", () => link.sessionOver());
				upstream.on("close", () => link.sessionOver());
				secured.on("close", () => {
					this.links.delete(link);
					upstream.destroy();
				});
			});
		};
		secured.on("data", reading);
	}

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

	private listener(machine: string): Promise<Listener> {
		const known = this.listeners.get(machine);
		if (known) return known;

		const started = this.listen(machine);
		this.listeners.set(machine, started);
		return started;
	}

	private listen(machine: string): Promise<Listener> {
		const listener = spawn(ATTENDED, [cliBinary(), "serve", "--port", "0"], {
			env: {
				...this.otherMachine,
				TRUNK_TAILSCALE: join(process.cwd(), TAILSCALE_STAND_IN),
				TAILSCALE_STAND_IN_STATUS: this.status(machine, "the owner"),
				TRUNK_ACCOUNTS: this.files.accounts,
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
				if (listening) {
					resolve({ process: listener, port: Number(listening[1]) });
				}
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

	private status(machine: string, signedIn: ReachedAs): string {
		const path = join(this.files.directory, `${machine}.json`);
		const login = LOGINS[signedIn];
		const user =
			login === null ? {} : { [USER_IDS[signedIn]]: { LoginName: login } };
		const tags = login === null ? { Tags: ["tag:device"] } : {};
		const peers = Object.fromEntries(
			OTHER_MACHINES.filter((other) => other !== machine).map((other) => [
				`nodekey:${other}`,
				{
					UserID: USER_IDS["the owner"],
					DNSName: `${other}.${TAILNET_SUFFIX}.`,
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
					DNSName: `${machine}.${TAILNET_SUFFIX}.`,
					TailscaleIPs: [addressOf(machine)],
					CapMap: { https: null },
					...tags,
				},
				User: user,
				Peer: peers,
				CurrentTailnet: {
					MagicDNSSuffix: TAILNET_SUFFIX,
					MagicDNSEnabled: true,
				},
			}),
		);

		return path;
	}
}

/** Writes what every other machine shares with, the secret Turn On left and the
 *  accounts it has, one a person signs in to, and returns where the accounts
 *  are. It writes them before any Trunk there starts, since each of those reads
 *  them as it starts and a file written again is empty for a moment. */
function arrangeSharing(
	directory: string,
	otherMachine: NodeJS.ProcessEnv,
): string {
	const store = String(otherMachine.TRUNK_DATA_DIR);
	mkdirSync(store, { recursive: true });
	writeFileSync(join(store, "sharing-secret"), SECRET, { mode: 0o600 });
	const accounts = join(directory, "accounts.plist");
	writeAccounts(accounts, ["ada"]);

	return accounts;
}

function addressOf(machine: string): string {
	return `100.64.0.${10 + OTHER_MACHINES.indexOf(machine)}`;
}

function requireStream<T>(stream: T | null): T {
	if (!stream) throw new Error("the Trunk was spawned without piped stdio");

	return stream;
}

/** The machine's own name in the full one the tailnet gives it. */
function machineIn(name: string): string {
	return itemAt(name.split("."), 0);
}
