import { mkdtempSync, rmSync } from "node:fs";
import { createServer, type Server } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** Listens where a drive instance does and refuses every request. */
export class RefusingInstance {
	readonly dir = mkdtempSync(join(tmpdir(), "trunk-drive-test-"));
	private readonly server: Server;

	constructor(reason: string) {
		this.server = createServer((socket) => {
			socket.once("data", () =>
				socket.end(JSON.stringify({ ok: false, error: reason })),
			);
		});
	}

	listen(): Promise<void> {
		return new Promise((listening) => {
			this.server.listen(join(this.dir, "drive.sock"), listening);
		});
	}

	close(): Promise<void> {
		return new Promise((closed) => {
			this.server.close(() => {
				rmSync(this.dir, { recursive: true });
				closed();
			});
		});
	}
}
