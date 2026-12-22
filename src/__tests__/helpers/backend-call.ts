import { type MockedFunction, vi } from "vitest";
import type { CommandName, safeInvoke } from "../../lib/invoke.js";

/** A call to the backend, for a test to mock. Tauri's own `invoke` takes any
 *  string, so a mock typed from it can answer a command that does not exist. */
export type BackendCall = (
	cmd: CommandName,
	args?: Record<string, unknown>,
) => Promise<unknown>;

/** A `safeInvoke` the test file replaced with a mock, which the test answers for every
 *  command at once. */
export function mockedBackend(
	replaced: typeof safeInvoke,
): MockedFunction<BackendCall> {
	return vi.mocked(replaced as BackendCall);
}
