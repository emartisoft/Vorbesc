# Voice models

Place Piper voice files in this folder. Each voice requires two files:

```
<name>.onnx
<name>.onnx.json
```

Example (Romanian):

```
ro_RO-mihai-medium.onnx
ro_RO-mihai-medium.onnx.json
```

Models: <https://huggingface.co/rhasspy/piper-voices>

The application lists `.onnx` files in this folder. A voice can be selected
without its `.onnx.json` configuration file, but speech synthesis cannot start.
Use the **Refresh** button in the interface after adding new files.
