import { UpdatePreparation } from "../../lib/updates/updates-lifecycle.js";
import { anUpdatePermit } from "./update-permit.js";

export class RecordedPreparation {
	readonly calls: string[] = [];
	readonly coordinator = new UpdatePreparation({
		prepare: async () => {
			this.calls.push("prepare");
			return anUpdatePermit("permit");
		},
		drained: async () => {},
		install: async () => {
			this.calls.push("install");
		},
		abort: async () => {
			this.calls.push("abort");
		},
		freeze: () => {},
		unfreeze: () => {},
		settle: async () => {},
		setWaiting: () => {},
	});
}
