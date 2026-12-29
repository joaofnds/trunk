import { fireEvent, screen, within } from "@testing-library/svelte";
import type { RevSpec } from "../../../lib/command-arguments.js";
import { DiffPreferences } from "../../../lib/diff/diff-preferences.svelte.js";
import { creditsReply } from "../credits-reply.js";
import { SPLIT_ROW } from "../diff-parts.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { BLAME, renderCreditedCommit } from "./credited-diff.js";
import { nonMergeCommit } from "./diff-panel-files.js";

const ANY_RUN = /^Show where these lines last changed\. /;

export async function openCreditsBetweenHalves(host: RepositoryReadHost) {
	host.answers("line_credits", (args) =>
		creditsReply(args, authorAt(args.side)),
	);

	const diffPreferences = new DiffPreferences();
	diffPreferences.layoutMode.choose("split");
	renderCreditedCommit({ diffPreferences });

	await fireEvent.click(screen.getByRole("button", { name: BLAME }));
	await screen.findAllByRole("button", { name: ANY_RUN });
}

function authorAt(side: RevSpec) {
	return JSON.stringify(side).includes(nonMergeCommit.parent_oids[0])
		? "Bo Chen"
		: "Ana Lima";
}

export function authorsByRow(): string[][] {
	return Array.from(document.querySelectorAll<HTMLElement>(SPLIT_ROW)).map(
		(row) =>
			within(row)
				.queryAllByRole("button", { name: ANY_RUN })
				.map(
					(run) =>
						run.getAttribute("aria-label")?.match(/\. (\w+ \w+),/)?.[1] ?? "",
				),
	);
}
