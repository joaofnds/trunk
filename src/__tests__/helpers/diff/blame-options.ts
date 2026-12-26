import { fireEvent, screen } from "@testing-library/svelte";
import type { CommandArguments } from "../../../lib/command-arguments.js";
import type { CommandError } from "../../../lib/command-replies.js";
import { creditsReply } from "../credits-reply.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { BLAME, RUN } from "./credited-diff.js";
import { menuOffers, openMore } from "./diff-panel-host.js";

export const REFUSAL = "fatal: could not open object name list: missing-revs";

export function refuseIgnoreList(args: CommandArguments["line_credits"]) {
	if (args.ignoreLists === "applied") {
		throw {
			code: "blame_ignore_list",
			message: REFUSAL,
		} satisfies CommandError;
	}

	return creditsReply(args, "Ana Lima");
}

export function detectionsRead(host: RepositoryReadHost): unknown[] {
	return host.sent("line_credits").map(({ detection }) => detection);
}

export async function openBlameOptions(host: RepositoryReadHost) {
	await fireEvent.click(screen.getByRole("button", { name: BLAME }));
	await screen.findAllByRole("button", { name: RUN });
	await openMore(host);
}

export async function chooseBlameOption(
	host: RepositoryReadHost,
	text: string,
) {
	await menuOffers(host, text);
	host.contextMenu.choose(text);
}
