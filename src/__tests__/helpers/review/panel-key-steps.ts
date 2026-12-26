import {
	commitThread,
	done,
	NEEDS_ME,
	ONE_ON_MAIN,
	type ReviewPanelHost,
} from "../review-panel-host.js";
import { press } from "./review-panel-keys.js";

const NOTES = ["first", "second", "third"].map((id) =>
	commitThread(id, `${id} note`),
);

export async function openAndSettle(
	host: ReviewPanelHost,
	id: string,
	...keys: readonly string[]
): Promise<void> {
	host.holds({ commits: ONE_ON_MAIN, threads: NOTES });
	await host.open({ threadFilter: NEEDS_ME });
	await press(...keys);
	host.holds({
		commits: ONE_ON_MAIN,
		threads: NOTES.map((note) => (note.id === id ? done(note) : note)),
	});
	await host.refresh();
}

export async function openRecordingJumps(
	host: ReviewPanelHost,
	jumps: string[],
): Promise<void> {
	await host.open({ onjump: ({ id }) => jumps.push(id) });
}
