import { onTestFinished } from "vitest";

const HEARD = [
	"keydown",
	"beforeinput",
	"input",
	"pointerdown",
	"click",
	"mouseup",
];

export function recordHeardInput(): readonly string[] {
	const heard: string[] = [];
	const listening = new AbortController();
	for (const name of HEARD) {
		window.addEventListener(name, () => heard.push(name), {
			signal: listening.signal,
		});
	}
	onTestFinished(() => listening.abort());

	return heard;
}
