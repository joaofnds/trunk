import type { CommandName } from "../../lib/command-name.js";

/** A call to the backend, for a test to mock. Tauri's own `invoke` takes any
 *  string, so a mock typed from it can answer a command that does not exist. */
export type BackendCall = (
	cmd: CommandName,
	args?: Record<string, unknown>,
) => Promise<unknown>;
