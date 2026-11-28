# Errors of the Blender / Painter runner (avipack_core::tools::codes) and Painter session warnings
# (avipack_core::tools::painter_session::codes). $detail is the technical detail in English, for a details box.
# On a .spp file the derive step adds $tool = painter, so the message also says how to go on without Painter.

-painter-by-hand = To go on without it: open the project in Substance 3D Painter yourself, export its textures (File > Export Textures) into a folder, add that folder as a texture input and remove the .spp file from the inputs.

error-tool-io = A working file in the app's cache could not be read or written.{ $tool ->
        [painter] {" "}{ -painter-by-hand }
       *[other] {""}
    }
error-tool-spawn = { $exe } could not be started.{ $tool ->
        [painter] {" "}Security software or a company policy may block it, or it may need you to sign in first. { -painter-by-hand }
       *[other] {""}
    }
error-tool-timeout = The step took longer than { $seconds } seconds and was stopped.{ $tool ->
        [painter] {" "}{ -painter-by-hand }
       *[other] {""}
    }
error-tool-cancelled = The step was cancelled.
error-tool-script-failed = A script inside Blender or Substance 3D Painter failed.{ $tool ->
        [painter] {" "}{ -painter-by-hand }
       *[other] {""}
    }
error-tool-no-result = Blender or Substance 3D Painter stopped without finishing the step. The file may be damaged or made with a version that is not supported.{ $tool ->
        [painter] {" "}{ -painter-by-hand }
       *[other] {""}
    }
error-tool-bad-result = Blender or Substance 3D Painter returned something unexpected.{ $tool ->
        [painter] {" "}{ -painter-by-hand }
       *[other] {""}
    }
error-painter-remote = { $app } could not talk to the Substance 3D Painter it started. Security software or a firewall may block the connection on this computer. { -painter-by-hand }
error-painter-wrong-instance = A Substance 3D Painter that { $app } did not start answered, so { $app } stopped to leave it alone. { -painter-by-hand }
error-painter-port-in-use = A Substance 3D Painter with remote scripting is already running (port { $port }). Save your work and close it, then try again: { $app } starts its own Painter, and only one Painter can use remote scripting at a time. { -painter-by-hand }
error-painter-exited = The Substance 3D Painter that { $app } started closed unexpectedly. It may have crashed, been closed, been stopped by security software, or be waiting for you to sign in. { -painter-by-hand }

warn-painter-original-open = { $file } is open in Substance 3D Painter. Changes there that are not saved are not used: save them first, then read the textures again.
