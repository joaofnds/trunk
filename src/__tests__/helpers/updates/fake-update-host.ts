import type { UpdatePermit } from "../../../lib/command-replies.js";
import type { PreparationHost } from "../../../lib/updates/updates-lifecycle.js";
import { anUpdatePermit } from "../update-permit.js";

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
	freeze() {
		this.frozen = true;
	}
	unfreeze() {
		this.frozen = false;
	}
	async settle() {}
	cancellable = false;
	setWaiting(value: boolean) {
		this.cancellable = value;
	}
}
