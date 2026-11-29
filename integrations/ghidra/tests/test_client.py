import importlib.util
from pathlib import Path
import unittest

spec=importlib.util.spec_from_file_location('thanos_ghidra_client',Path(__file__).resolve().parents[1]/'client.py')
client=importlib.util.module_from_spec(spec);spec.loader.exec_module(client)
class EndpointTests(unittest.TestCase):
    def test_only_literal_loopback_is_accepted(self):
        self.assertEqual(client.loopback_endpoint('127.0.0.1:15432'),('127.0.0.1',15432))
        for text in ['example.com:15432','192.0.2.1:15432','localhost:15432','0.0.0.0:15432','127.0.0.1:0','127.0.0.1:65536','127.0.0.1:not-a-port']:
            with self.subTest(endpoint=text):
                with self.assertRaises(ValueError):client.loopback_endpoint(text)
if __name__=='__main__':unittest.main()
