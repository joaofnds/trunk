import type { PickerKeyContext } from "../../../lib/picker/recent-picker-keys.js";

export function keyContext(
	key: string,
	queryEmpty: boolean,
	held: Partial<PickerKeyContext> = {},
): PickerKeyContext {
	return {
		key,
		queryEmpty,
		command: false,
		shift: false,
		completes: false,
		...held,
	};
}
