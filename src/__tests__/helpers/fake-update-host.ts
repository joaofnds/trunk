import type { UpdatePermit } from "../../lib/command-replies.js";
import type { PreparationHost } from "../../lib/updates/updates-lifecycle.js";
import { anUpdatePermit } from "./update-permit.js";

/** What restarts the app into an update, recording each step it is asked for. */
export class FakeUpdateHost implements PreparationHost {
	calls: string[] = [];
	frozen = false;
	async prepare(version: string) {
		this.calls.push(`prepare:${version}`);
		return anUpdatePermit("permit");
	}
	async drained(permit: UpdatePermit) {
		this.calls.push(`drained:${permit}`);
	}
	async install(version: string, permit: UpdatePermit) {
		this.calls.push(`install:${version}:${permit}`);
	}
	async abort(permit: UpdatePermit) {
		this.calls.push(`abort:${permit}`);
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
