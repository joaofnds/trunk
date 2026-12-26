import type { Draft, ReviewId } from "../command-replies.js";
import type {
	ReviewComposerCapture,
	ReviewComposerTarget,
} from "./composer-target.js";

export function isDraftOn(
	draft: Draft,
	target: ReviewComposerTarget,
	captured: ReviewComposerCapture,
): boolean {
	return (
		draft.commit_oid === target.commitOid && isDraftOnLines(draft, captured)
	);
}

export function isDraftOnLines(
	{ lines, whole_file }: Draft,
	captured: ReviewComposerCapture,
): boolean {
	return (
		whole_file === captured.wholeFile &&
		lines.file_path === captured.lines.file_path &&
		lines.source === captured.lines.source &&
		lines.side === captured.lines.side &&
		lines.start_line === captured.lines.start_line &&
		lines.end_line === captured.lines.end_line
	);
}

export function draftOn(
	target: ReviewComposerTarget,
	{ lines, wholeFile }: ReviewComposerCapture,
	text: string,
): Draft {
	return { text, commit_oid: target.commitOid, lines, whole_file: wholeFile };
}

export function mayLandIn(
	begunIn: string | null,
	active: ReviewId | null,
): boolean {
	return begunIn === null || begunIn === active;
}
