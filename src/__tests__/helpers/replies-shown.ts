import { setImmediate } from "node:timers/promises";
import { tick } from "svelte";

/** One turn of the event loop runs everything those replies lead to, however
 *  many steps that is, so a test need not know the number. */
export async function repliesShown(): Promise<void> {
	await setImmediate();
	await tick();
}
