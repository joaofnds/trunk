import type { PreparationHost } from "../../lib/updates/updates-lifecycle.js";

/** What restarts the app into an update, recording each step it is asked for. */
export class FakeUpdateHost implements PreparationHost {
	calls: string[] = [];
	frozen = false;
	async prepare(version: string) {
		this.calls.push(`prepare:${version}`);
		return "permit";
	}
	async drained(token: string) {
		this.calls.push(`drained:${token}`);
	}
	async install(version: string, token: string) {
		this.calls.push(`install:${version}:${token}`);
	}
	async abort(token: string) {
		this.calls.push(`abort:${token}`);
	}
	freeze(value: boolean) {
		this.frozen = value;
	}
	async settle() {}
	cancellable = false;
	waiting(value: boolean) {
		this.cancellable = value;
	}
}
