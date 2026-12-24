import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import WelcomeScreen from "../../components/WelcomeScreen.svelte";
import { repliesShown } from "./replies-shown.js";

type WelcomeProps = ComponentProps<typeof WelcomeScreen>;

/** The screen of a tab with no repository, and each repository it asked to
 *  open, or "choose" where it asked for a folder choice. */
export async function showWelcomeScreen(
	props: Partial<WelcomeProps> = {},
): Promise<readonly unknown[]> {
	const asked: unknown[] = [];
	render(WelcomeScreen, {
		props: {
			opening: null,
			error: null,
			onopen: (...[repository]: Parameters<WelcomeProps["onopen"]>) =>
				asked.push(repository ?? "choose"),
			...props,
		},
	});
	await repliesShown();

	return asked;
}
