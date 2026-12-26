import json
import unittest

from repository_sources import ROOT

REPLACED_WHOLE = ('an overlay replaces the list of windows whole, so a change to the shipped window that is not copied '
                  'into it is missing from the build it configures')


def config(path):
    return json.loads((ROOT / path).read_text())


def shipped_windows(**own_keys):
    """The windows of the shipped app, each with the keys an overlay adds."""
    return [{**window, **own_keys} for window in config('src-tauri/tauri.conf.json')['app']['windows']]


class OverlayWindows(unittest.TestCase):
    def test_the_dev_window_is_the_shipped_one_and_takes_a_click_from_the_background(self):
        self.assertEqual(config('tauri.dev.conf.json')['app']['windows'], shipped_windows(acceptFirstMouse=True),
                         REPLACED_WHOLE)

    def test_the_drive_window_is_the_shipped_one_out_of_the_users_sight(self):
        self.assertEqual(config('tauri.drive.conf.json')['app']['windows'],
                         shipped_windows(visible=False, focus=False, incognito=True),
                         f'{REPLACED_WHOLE}; and a drive window that is visible or focused covers the user\'s screen '
                         'before the drive route can send it to the back, while one that is not incognito keeps a '
                         'WebKit store under ~/Library that every drive instance shares')

    def test_each_build_has_a_name_of_its_own(self):
        names = [config(path)['productName']
                 for path in ('src-tauri/tauri.conf.json', 'tauri.dev.conf.json', 'tauri.drive.conf.json')]

        self.assertEqual(names, ['Trunk', 'Trunk Dev', 'Trunk Drive'], 'macOS tells running apps apart by name')


if __name__ == '__main__':
    unittest.main()
