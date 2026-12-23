import { setImmediate } from "node:timers/promises";
import { tick } from "svelte";

/** Resolves once every reply already on its way is taken and shown. One turn of
 *  the event loop runs everything those replies lead to, however many steps
 *  that is, so a test need not know the number. */
export async function repliesShown(): Promise<void> {
	await setImmediate();
	await tick();
}
