import { mockIPC } from "@tauri-apps/api/mocks";

export function answerDialogs(
	pressed: (buttons: unknown) => string,
): unknown[] {
	const asked: unknown[] = [];
	mockIPC((command, args) => {
		if (command !== "plugin:dialog|message") return null;

		const { message, buttons } = args as { message: string; buttons: unknown };
		asked.push({ message, buttons });

		return pressed(buttons);
	});

	return asked;
}
