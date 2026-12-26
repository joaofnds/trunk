import type { Thread, ThreadState } from "../../../lib/command-replies.js";
import { aStateChange } from "../thread-fixture.js";

export function movedTo(thread: Thread, state: ThreadState): Thread {
	return {
		...thread,
		state,
		history: [...thread.history, aStateChange({ state, channel: "human" })],
	};
}
