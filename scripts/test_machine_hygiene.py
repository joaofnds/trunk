import unittest

from repository_sources import repository_sources

DISPLAY_CONFIGURATION = 'macOS keeps the arrangement and modes a tool gives a display after the tool exits'
COLORSYNC = 'ColorSync keeps every device registered with it, and the profiles it was given, across reboots'
SYSTEM_SETTING = 'a system setting a tool changes stays changed after the tool exits'
GLOBAL_GIT = 'git configuration outside the repository changes git for every repository the user has'

LASTING_STATE = {
    'CGVirtualDisplay': 'WindowServer keeps every virtual display it is shown until it restarts, with a backstop window '
                        'and a color timer that stalls its main thread, and ColorSync, Spaces and the display '
                        'preferences keep its identity after a reboot (docs/build-environment.md)',
    'CGBeginDisplayConfiguration': DISPLAY_CONFIGURATION,
    'CGConfigureDisplay': DISPLAY_CONFIGURATION,
    'CGDisplaySetDisplayMode': DISPLAY_CONFIGURATION,
    'ColorSyncRegisterDevice': COLORSYNC,
    'ColorSyncDeviceSetCustomProfiles': COLORSYNC,
    'lsregister': 'LaunchServices keeps a registration after its bundle is gone',
    'hdiutil attach': 'a disk image stays mounted after the tool exits, and LaunchServices records every app on it',
    'launchctl': 'a launch agent a tool loads outlives the tool and starts again at every login',
    'tccutil': 'tccutil withdraws privacy permissions the user granted, and only the user can grant them again',
    'defaults write': 'a preference a tool writes stays in the user\'s preferences after the tool exits',
    'defaults delete': 'a preference a tool deletes is gone from the user\'s preferences for good',
    'pmset': SYSTEM_SETTING,
    'systemsetup': SYSTEM_SETTING,
    'networksetup': SYSTEM_SETTING,
    'killall': 'killall stops every process with the name, the installed Trunk the user is running included',
    'config --global': GLOBAL_GIT,
    'config --system': GLOBAL_GIT,
}

# The one place Trunk itself leaves lasting state, because the user turned it on and it is
# meant to outlive the app: what a call may be in, and why. A tool or test still may not.
DIRECTED = {
    ('launchctl', 'src-tauri/src/sharing/mac/launchd.rs'):
        'the Sharing setting loads its launch agent when the user turns sharing on and boots it out when they turn '
        'it off (docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md)',
}

TESTS = b'#[cfg(test)]'


def lasting_users(call, sources, directed):
    """The sources that make `call`. A source `directed` names for it is exempt only in its shipped code, the text
    before its tests, since a test is a tool too."""
    users = []
    for name, content in sources:
        if (call, name) in directed:
            content = content.partition(TESTS)[2]
        if call.encode() in content:
            users.append(name)

    return users


class MachineHygiene(unittest.TestCase):
    def test_no_tool_leaves_machine_state_that_outlives_it(self):
        sources = list(repository_sources(besides=__file__))
        for call, consequence in LASTING_STATE.items():
            with self.subTest(call):
                self.assertEqual(lasting_users(call, sources, DIRECTED), [], consequence)

    def test_every_directed_use_is_still_there(self):
        sources = dict(repository_sources(besides=__file__))
        for call, name in DIRECTED:
            with self.subTest(f'{call} in {name}'):
                shipped = sources.get(name, b'').partition(TESTS)[0]

                self.assertIn(call.encode(), shipped, 'an exemption nothing uses would admit the next one')

    def test_a_directed_source_is_exempt_in_its_shipped_code_alone(self):
        directed = {('launchctl', 'src/agent.rs'): 'the agent loads its job'}
        shipped = b'Command::new("/bin/launchctl")\n'

        users = lasting_users('launchctl', [('src/agent.rs', shipped + TESTS + b'\nmod tests {}\n'),
                                            ('scripts/elsewhere.sh', shipped)], directed)

        self.assertEqual(users, ['scripts/elsewhere.sh'])

    def test_a_directed_source_is_not_exempt_in_its_tests(self):
        directed = {('launchctl', 'src/agent.rs'): 'the agent loads its job'}
        shipped = b'Command::new("/bin/launchctl")\n'

        users = lasting_users('launchctl', [('src/agent.rs', shipped + TESTS + b'\nmod tests { ' + shipped + b' }\n')],
                              directed)

        self.assertEqual(users, ['src/agent.rs'])


if __name__ == '__main__':
    unittest.main()
