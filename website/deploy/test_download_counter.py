import datetime
import json
from pathlib import Path
import tempfile
import time
import unittest

from download_counter import update, add_range

WIN = 'MahiStudio-0.1.5-windows-x86_64-Setup.exe'
MAC = 'MahiStudio-0.1.5-macos-universal.zip'
LIN = 'mahistudio-0.1.4-1-aarch64.pkg.tar.zst'

def line(file=WIN, code=200, count=100, agent='Mozilla/5.0', method='GET',
         interval='-', client='192.0.2.1', finished='OK', age=0):
    date=datetime.datetime.fromtimestamp(time.time()-age,datetime.timezone.utc)
    stamp=date.strftime('%d/%b/%Y:%H:%M:%S %z')
    suffix = '' if finished is None else f' "{interval}" "{finished}"'
    return (f'{client} - - [{stamp}] "{method} /download/{file} HTTP/2.0" '
            f'{code} {count} "-" "{agent}"{suffix}\n')

class Counter(unittest.TestCase):
    def setUp(self):
        temp=tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base=Path(temp.name)
        self.log=self.base/'nginx.log'
        self.log.touch()
        self.output=self.base/'public.json'
        for file in (WIN,MAC,LIN):
            (self.base/file).write_bytes(bytes(100))
        (self.base/'SHA256SUMS-0.1.5.txt').write_text(''.join('a'*64+'  '+n+'\n' for n in (WIN,MAC,LIN)))
    def step(self,*rows):
        with self.log.open('a') as f:
            f.writelines(rows)
        update(self.log,self.base,self.base,self.output)
        return json.loads(self.output.read_text())
    def test_import_and_restart(self):
        data=self.step(line(WIN,finished=None),line(MAC),line(LIN),line(WIN))
        self.assertEqual(data,dict(total=4,platforms=dict(windows=2,macos=1,linux=1),
                                   files={WIN:2,MAC:1,LIN:1}))
        self.assertEqual(data,self.step())
        self.output.unlink()
        self.assertEqual(data,self.step())
    def test_ignore_probes_bots_updater_and_incomplete(self):
        out=self.step(line(agent='Googlebot'),line(agent='Mozilla/5.0 preview'),line(agent='-'),
                      line(method='HEAD'),line(code=404),line(code=499),line(count=0),
                      line(count=50,finished=None),line(count=10,code=206,finished=None),
                      line(finished='-'),line(WIN+'.sha256'),line('bad.exe'),line('SHA256SUMS-0.1.5.txt'),
                      line(code=206,count=100,interval='bytes 0-99/200'),
                      line().replace('/download/','/updates/'))
        self.assertEqual(out['total'],0)
    def test_overlap_and_resume(self):
        tail=line(code=206,count=70,interval='bytes 30-99/100')
        self.assertEqual(self.step(tail,tail)['total'],0)
        self.assertEqual(self.step(line(count=40,finished='-'))['total'],1)
        self.assertEqual(self.step(tail)['total'],1)
        self.assertEqual(self.step(line(code=206,interval='bytes 0-99/100'))['total'],2)
        self.assertEqual(add_range([[0,10],[30,40]],9,31),[[0,40]])
    def test_ranges_cannot_cross_file_client_or_time(self):
        self.assertEqual(self.step(line(count=60),line(MAC,count=60),
            line(LIN,count=60,age=7*3600),line(code=206,count=40,interval='bytes 60-99/100',client='192.0.2.2'),
            line(LIN,code=206,count=40,interval='bytes 60-99/100'))['total'],0)
        for file in ['state.json','public.json']:
            data=(self.base/file).read_text()
            self.assertNotIn('192.0.2.',data)
            self.assertNotIn('Mozilla',data)
        self.assertNotIn('pending',self.output.read_text())
    def test_log_rotation_late_write_and_truncation(self):
        self.assertEqual(self.step(line())['total'],1)
        rotated=self.log.rename(self.base/'nginx.log.1')
        with rotated.open('a') as f:
            f.write(line(MAC))
        self.assertEqual(self.step(line(LIN))['total'],3)
        self.assertEqual(self.step()['total'],3)
        self.log.write_text(line(MAC))
        self.assertEqual(self.step()['total'],4)
    def test_split_log_line(self):
        row=line()
        self.assertEqual(self.step(row[:60])['total'],0)
        self.assertEqual(self.step(row[60:])['total'],1)
        self.assertEqual(self.step()['total'],1)

if __name__=='__main__':
    unittest.main()
