import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import WelcomeScreen from "../../components/WelcomeScreen.svelte";
import { repliesShown } from "./replies-shown.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

type WelcomeProps = ComponentProps<typeof WelcomeScreen>;

export async function showWelcomeScreen(
	props: Partial<WelcomeProps> = {},
): Promise<readonly unknown[]> {
	const asked: unknown[] = [];
	render(WelcomeScreen, {
		props: {
			opening: null,
			failure: null,
			onopen: (...[repository]: Parameters<WelcomeProps["onopen"]>) =>
				asked.push(repository ?? "choose"),
			...props,
		},
	});
	await repliesShown();

	return asked;
}

export const rememberRecents = (
	host: RepositoryReadHost,
	...repositories: readonly { name: string; path: string }[]
) => host.preferences.set("recent_repos", repositories);
