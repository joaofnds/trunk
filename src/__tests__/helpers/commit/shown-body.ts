import { screen } from "@testing-library/svelte";
import { LONGEST_WHOLE_BODY } from "../../../lib/commit/commit-body-clamp.js";
import { press } from "../press-button.js";
import { recordReveals } from "../reveal-recorder.js";
import { aCommitDetail, ShownCommitDetail } from "../shown-commit-detail.js";
import { writeIn } from "../write-in.js";

export function bodyLines(count: number): string {
	return Array.from({ length: count }, (_, i) => `body line ${i}`).join("\n");
}

export const longBody = bodyLines(LONGEST_WHOLE_BODY + 1);

export function showBody(body: string | null) {
	return ShownCommitDetail.show({ commitDetail: aCommitDetail({ body }) });
}

export function bodyShown() {
	const body = screen.queryByTestId("commit-body");
	const button = screen.queryByRole("button", { name: /^Show (more|less)$/ });

	return {
		clamped: body?.dataset.clamped,
		offers: button?.textContent?.trim(),
	};
}

export const FIND = "Find in commit message…";

const bodyMatchPastTheLimit = `${longBody}\nNULL check`;

export function currentMatch(): Element | null {
	return document.querySelector("mark");
}

export async function findNull(): Promise<readonly Element[]> {
	const revealed = recordReveals();
	await showBody(bodyMatchPastTheLimit);
	await press("Find in commit message");
	await writeIn(FIND, "null");

	return revealed;
}
