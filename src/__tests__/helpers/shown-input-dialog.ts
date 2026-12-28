import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import InputDialog from "../../components/InputDialog.svelte";

type Answer =
	| "closed"
	| { readonly submitted: Readonly<Record<string, string>> };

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
			onsubmit: async (submitted) => {
				answers.push({ submitted });
				return null;
			},
			onclose: () => answers.push("closed"),
			...props,
		},
	});

	return answers;
}

export const branchNameField = () =>
	screen.getByRole("textbox", { name: "Branch name" });

export const writeBranchName = (value: string) =>
	fireEvent.input(branchNameField(), { target: { value } });

/** Answers every submit with a refusal of the name. */
export function showDialogRefusing(reason: string): readonly Answer[] {
	const answers: Answer[] = [];
	showInputDialog({
		onsubmit: async (submitted) => {
			answers.push({ submitted });
			return { field: "name", reason };
		},
		onclose: () => answers.push("closed"),
	});

	return answers;
}
