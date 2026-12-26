import { EventEmitter } from "node:events";

export class FakeInstance extends EventEmitter {
	killed = false;

	kill(): boolean {
		this.killed = true;

		return true;
	}
}
