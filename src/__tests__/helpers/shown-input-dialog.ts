import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import InputDialog from "../../components/InputDialog.svelte";

type Answer =
	| "cancelled"
	| { readonly submitted: Readonly<Record<string, string>> };

/** A dialog that asks for a branch's name, and what it was answered. */
export function showInputDialog(
	props: Partial<ComponentProps<typeof InputDialog>> = {},
): readonly Answer[] {
	const answers: Answer[] = [];
	render(InputDialog, {
		props: {
			title: "Create Branch",
			confirmLabel: "OK",
			fields: [
				{
					key: "name",
					label: "Branch name",
					required: true,
					placeholder: "feature/...",
				},
			],
			onsubmit: (submitted) => answers.push({ submitted }),
			oncancel: () => answers.push("cancelled"),
			...props,
		},
	});

	return answers;
}
