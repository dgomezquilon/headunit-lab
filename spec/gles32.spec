# OpenGL ES 3.2 core, extracted from Khronos gl.xml by spec/extract.py. Do not edit.
# kind name return param:type | param:cstr | param:in|out=element=length | param:ptr
auto glActiveShaderProgram void pipeline:u32 program:u32
auto glActiveTexture void texture:u32
auto glAttachShader void program:u32 shader:u32
auto glBeginQuery void target:u32 id:u32
auto glBeginTransformFeedback void primitiveMode:u32
auto glBindAttribLocation void program:u32 index:u32 name:cstr
manual glBindBuffer void target:u32 buffer:u32
auto glBindBufferBase void target:u32 index:u32 buffer:u32
auto glBindBufferRange void target:u32 index:u32 buffer:u32 offset:isize size:isize
auto glBindFramebuffer void target:u32 framebuffer:u32
auto glBindImageTexture void unit:u32 texture:u32 level:i32 layered:u8 layer:i32 access:u32 format:u32
auto glBindProgramPipeline void pipeline:u32
auto glBindRenderbuffer void target:u32 renderbuffer:u32
auto glBindSampler void unit:u32 sampler:u32
auto glBindTexture void target:u32 texture:u32
auto glBindTransformFeedback void target:u32 id:u32
manual glBindVertexArray void array:u32
auto glBindVertexBuffer void bindingindex:u32 buffer:u32 offset:isize stride:i32
auto glBlendBarrier void
auto glBlendColor void red:f32 green:f32 blue:f32 alpha:f32
auto glBlendEquation void mode:u32
auto glBlendEquationSeparate void modeRGB:u32 modeAlpha:u32
auto glBlendEquationSeparatei void buf:u32 modeRGB:u32 modeAlpha:u32
auto glBlendEquationi void buf:u32 mode:u32
auto glBlendFunc void sfactor:u32 dfactor:u32
auto glBlendFuncSeparate void sfactorRGB:u32 dfactorRGB:u32 sfactorAlpha:u32 dfactorAlpha:u32
auto glBlendFuncSeparatei void buf:u32 srcRGB:u32 dstRGB:u32 srcAlpha:u32 dstAlpha:u32
auto glBlendFunci void buf:u32 src:u32 dst:u32
auto glBlitFramebuffer void srcX0:i32 srcY0:i32 srcX1:i32 srcY1:i32 dstX0:i32 dstY0:i32 dstX1:i32 dstY1:i32 mask:u32 filter:u32
auto glBufferData void target:u32 size:isize data:in=u8=size usage:u32
auto glBufferSubData void target:u32 offset:isize size:isize data:in=u8=size
auto glCheckFramebufferStatus u32 target:u32
auto glClear void mask:u32
auto glClearBufferfi void buffer:u32 drawbuffer:i32 depth:f32 stencil:i32
auto glClearBufferfv void buffer:u32 drawbuffer:i32 value:in=f32=sizes::clear_buffer(buffer)
auto glClearBufferiv void buffer:u32 drawbuffer:i32 value:in=i32=sizes::clear_buffer(buffer)
auto glClearBufferuiv void buffer:u32 drawbuffer:i32 value:in=u32=sizes::clear_buffer(buffer)
auto glClearColor void red:f32 green:f32 blue:f32 alpha:f32
auto glClearDepthf void d:f32
auto glClearStencil void s:i32
auto glClientWaitSync u32 sync:sync flags:u32 timeout:u64
auto glColorMask void red:u8 green:u8 blue:u8 alpha:u8
auto glColorMaski void index:u32 r:u8 g:u8 b:u8 a:u8
auto glCompileShader void shader:u32
auto glCompressedTexImage2D void target:u32 level:i32 internalformat:u32 width:i32 height:i32 border:i32 imageSize:i32 data:in=u8=imageSize
auto glCompressedTexImage3D void target:u32 level:i32 internalformat:u32 width:i32 height:i32 depth:i32 border:i32 imageSize:i32 data:in=u8=imageSize
auto glCompressedTexSubImage2D void target:u32 level:i32 xoffset:i32 yoffset:i32 width:i32 height:i32 format:u32 imageSize:i32 data:in=u8=imageSize
auto glCompressedTexSubImage3D void target:u32 level:i32 xoffset:i32 yoffset:i32 zoffset:i32 width:i32 height:i32 depth:i32 format:u32 imageSize:i32 data:in=u8=imageSize
auto glCopyBufferSubData void readTarget:u32 writeTarget:u32 readOffset:isize writeOffset:isize size:isize
auto glCopyImageSubData void srcName:u32 srcTarget:u32 srcLevel:i32 srcX:i32 srcY:i32 srcZ:i32 dstName:u32 dstTarget:u32 dstLevel:i32 dstX:i32 dstY:i32 dstZ:i32 srcWidth:i32 srcHeight:i32 srcDepth:i32
auto glCopyTexImage2D void target:u32 level:i32 internalformat:u32 x:i32 y:i32 width:i32 height:i32 border:i32
auto glCopyTexSubImage2D void target:u32 level:i32 xoffset:i32 yoffset:i32 x:i32 y:i32 width:i32 height:i32
auto glCopyTexSubImage3D void target:u32 level:i32 xoffset:i32 yoffset:i32 zoffset:i32 x:i32 y:i32 width:i32 height:i32
auto glCreateProgram u32
auto glCreateShader u32 type_:u32
unsupported glCreateShaderProgramv u32 type_:u32 count:i32 strings:ptr
auto glCullFace void mode:u32
unsupported glDebugMessageCallback void callback:ptr userParam:ptr
auto glDebugMessageControl void source:u32 type_:u32 severity:u32 count:i32 ids:in=u32=count enabled:u8
unsupported glDebugMessageInsert void source:u32 type_:u32 id:u32 severity:u32 length:i32 buf:ptr
manual glDeleteBuffers void n:i32 buffers:in=u32=n
auto glDeleteFramebuffers void n:i32 framebuffers:in=u32=n
auto glDeleteProgram void program:u32
auto glDeleteProgramPipelines void n:i32 pipelines:in=u32=n
auto glDeleteQueries void n:i32 ids:in=u32=n
auto glDeleteRenderbuffers void n:i32 renderbuffers:in=u32=n
auto glDeleteSamplers void count:i32 samplers:in=u32=count
auto glDeleteShader void shader:u32
auto glDeleteSync void sync:sync
auto glDeleteTextures void n:i32 textures:in=u32=n
auto glDeleteTransformFeedbacks void n:i32 ids:in=u32=n
manual glDeleteVertexArrays void n:i32 arrays:in=u32=n
auto glDepthFunc void func:u32
auto glDepthMask void flag:u8
auto glDepthRangef void n:f32 f:f32
auto glDetachShader void program:u32 shader:u32
auto glDisable void cap:u32
manual glDisableVertexAttribArray void index:u32
auto glDisablei void target:u32 index:u32
auto glDispatchCompute void num_groups_x:u32 num_groups_y:u32 num_groups_z:u32
auto glDispatchComputeIndirect void indirect:isize
manual glDrawArrays void mode:u32 first:i32 count:i32
unsupported glDrawArraysIndirect void mode:u32 indirect:ptr
auto glDrawArraysInstanced void mode:u32 first:i32 count:i32 instancecount:i32
auto glDrawBuffers void n:i32 bufs:in=u32=n
manual glDrawElements void mode:u32 count:i32 type_:u32 indices:ptr
unsupported glDrawElementsBaseVertex void mode:u32 count:i32 type_:u32 indices:ptr basevertex:i32
unsupported glDrawElementsIndirect void mode:u32 type_:u32 indirect:ptr
unsupported glDrawElementsInstanced void mode:u32 count:i32 type_:u32 indices:ptr instancecount:i32
unsupported glDrawElementsInstancedBaseVertex void mode:u32 count:i32 type_:u32 indices:ptr instancecount:i32 basevertex:i32
unsupported glDrawRangeElements void mode:u32 start:u32 end:u32 count:i32 type_:u32 indices:ptr
unsupported glDrawRangeElementsBaseVertex void mode:u32 start:u32 end:u32 count:i32 type_:u32 indices:ptr basevertex:i32
auto glEnable void cap:u32
manual glEnableVertexAttribArray void index:u32
auto glEnablei void target:u32 index:u32
auto glEndQuery void target:u32
auto glEndTransformFeedback void
auto glFenceSync sync condition:u32 flags:u32
manual glFinish void
manual glFlush void
manual glFlushMappedBufferRange void target:u32 offset:isize length:isize
auto glFramebufferParameteri void target:u32 pname:u32 param:i32
auto glFramebufferRenderbuffer void target:u32 attachment:u32 renderbuffertarget:u32 renderbuffer:u32
auto glFramebufferTexture void target:u32 attachment:u32 texture:u32 level:i32
auto glFramebufferTexture2D void target:u32 attachment:u32 textarget:u32 texture:u32 level:i32
auto glFramebufferTextureLayer void target:u32 attachment:u32 texture:u32 level:i32 layer:i32
auto glFrontFace void mode:u32
auto glGenBuffers void n:i32 buffers:out=u32=n
auto glGenFramebuffers void n:i32 framebuffers:out=u32=n
auto glGenProgramPipelines void n:i32 pipelines:out=u32=n
auto glGenQueries void n:i32 ids:out=u32=n
auto glGenRenderbuffers void n:i32 renderbuffers:out=u32=n
auto glGenSamplers void count:i32 samplers:out=u32=count
auto glGenTextures void n:i32 textures:out=u32=n
auto glGenTransformFeedbacks void n:i32 ids:out=u32=n
auto glGenVertexArrays void n:i32 arrays:out=u32=n
auto glGenerateMipmap void target:u32
auto glGetActiveAttrib void program:u32 index:u32 bufSize:i32 length:out=i32=1 size:out=i32=1 type_:out=u32=1 name:out=u8=bufSize
auto glGetActiveUniform void program:u32 index:u32 bufSize:i32 length:out=i32=1 size:out=i32=1 type_:out=u32=1 name:out=u8=bufSize
auto glGetActiveUniformBlockName void program:u32 uniformBlockIndex:u32 bufSize:i32 length:out=i32=1 uniformBlockName:out=u8=bufSize
unsupported glGetActiveUniformBlockiv void program:u32 uniformBlockIndex:u32 pname:u32 params:ptr
unsupported glGetActiveUniformsiv void program:u32 uniformCount:i32 uniformIndices:in=u32=uniformCount pname:u32 params:ptr
auto glGetAttachedShaders void program:u32 maxCount:i32 count:out=i32=1 shaders:out=u32=maxCount
auto glGetAttribLocation i32 program:u32 name:cstr
unsupported glGetBooleani_v void target:u32 index:u32 data:ptr
auto glGetBooleanv void pname:u32 data:out=u8=sizes::state(pname)
auto glGetBufferParameteri64v void target:u32 pname:u32 params:out=i64=1
auto glGetBufferParameteriv void target:u32 pname:u32 params:out=i32=1
unsupported glGetBufferPointerv void target:u32 pname:u32 params:ptr
auto glGetDebugMessageLog u32 count:u32 bufSize:i32 sources:out=u32=count types:out=u32=count ids:out=u32=count severities:out=u32=count lengths:out=i32=count messageLog:out=u8=bufSize
auto glGetError u32
auto glGetFloatv void pname:u32 data:out=f32=sizes::state(pname)
auto glGetFragDataLocation i32 program:u32 name:cstr
auto glGetFramebufferAttachmentParameteriv void target:u32 attachment:u32 pname:u32 params:out=i32=1
unsupported glGetFramebufferParameteriv void target:u32 pname:u32 params:ptr
auto glGetGraphicsResetStatus u32
unsupported glGetInteger64i_v void target:u32 index:u32 data:ptr
unsupported glGetInteger64v void pname:u32 data:ptr
unsupported glGetIntegeri_v void target:u32 index:u32 data:ptr
manual glGetIntegerv void pname:u32 data:ptr
auto glGetInternalformativ void target:u32 internalformat:u32 pname:u32 count:i32 params:out=i32=count
unsupported glGetMultisamplefv void pname:u32 index:u32 val:ptr
auto glGetObjectLabel void identifier:u32 name:u32 bufSize:i32 length:out=i32=1 label:out=u8=bufSize
unsupported glGetObjectPtrLabel void ptr:ptr bufSize:i32 length:out=i32=1 label:out=u8=bufSize
unsupported glGetPointerv void pname:u32 params:ptr
auto glGetProgramBinary void program:u32 bufSize:i32 length:out=i32=1 binaryFormat:out=u32=1 binary:out=u8=bufSize
auto glGetProgramInfoLog void program:u32 bufSize:i32 length:out=i32=1 infoLog:out=u8=bufSize
unsupported glGetProgramInterfaceiv void program:u32 programInterface:u32 pname:u32 params:ptr
auto glGetProgramPipelineInfoLog void pipeline:u32 bufSize:i32 length:out=i32=1 infoLog:out=u8=bufSize
unsupported glGetProgramPipelineiv void pipeline:u32 pname:u32 params:ptr
auto glGetProgramResourceIndex u32 program:u32 programInterface:u32 name:cstr
auto glGetProgramResourceLocation i32 program:u32 programInterface:u32 name:cstr
auto glGetProgramResourceName void program:u32 programInterface:u32 index:u32 bufSize:i32 length:out=i32=1 name:out=u8=bufSize
auto glGetProgramResourceiv void program:u32 programInterface:u32 index:u32 propCount:i32 props:in=u32=propCount count:i32 length:out=i32=1 params:out=i32=count
auto glGetProgramiv void program:u32 pname:u32 params:out=i32=sizes::program_param(pname)
auto glGetQueryObjectuiv void id:u32 pname:u32 params:out=u32=1
auto glGetQueryiv void target:u32 pname:u32 params:out=i32=1
auto glGetRenderbufferParameteriv void target:u32 pname:u32 params:out=i32=1
unsupported glGetSamplerParameterIiv void sampler:u32 pname:u32 params:ptr
unsupported glGetSamplerParameterIuiv void sampler:u32 pname:u32 params:ptr
unsupported glGetSamplerParameterfv void sampler:u32 pname:u32 params:ptr
unsupported glGetSamplerParameteriv void sampler:u32 pname:u32 params:ptr
auto glGetShaderInfoLog void shader:u32 bufSize:i32 length:out=i32=1 infoLog:out=u8=bufSize
auto glGetShaderPrecisionFormat void shadertype:u32 precisiontype:u32 range:out=i32=2 precision:out=i32=1
auto glGetShaderSource void shader:u32 bufSize:i32 length:out=i32=1 source:out=u8=bufSize
auto glGetShaderiv void shader:u32 pname:u32 params:out=i32=1
manual glGetString ptr name:u32
manual glGetStringi ptr name:u32 index:u32
auto glGetSynciv void sync:sync pname:u32 count:i32 length:out=i32=1 values:out=i32=count
unsupported glGetTexLevelParameterfv void target:u32 level:i32 pname:u32 params:ptr
unsupported glGetTexLevelParameteriv void target:u32 level:i32 pname:u32 params:ptr
unsupported glGetTexParameterIiv void target:u32 pname:u32 params:ptr
unsupported glGetTexParameterIuiv void target:u32 pname:u32 params:ptr
auto glGetTexParameterfv void target:u32 pname:u32 params:out=f32=sizes::tex_param(pname)
auto glGetTexParameteriv void target:u32 pname:u32 params:out=i32=sizes::tex_param(pname)
auto glGetTransformFeedbackVarying void program:u32 index:u32 bufSize:i32 length:out=i32=1 size:out=i32=1 type_:out=u32=1 name:out=u8=bufSize
auto glGetUniformBlockIndex u32 program:u32 uniformBlockName:cstr
unsupported glGetUniformIndices void program:u32 uniformCount:i32 uniformNames:ptr uniformIndices:ptr
auto glGetUniformLocation i32 program:u32 name:cstr
unsupported glGetUniformfv void program:u32 location:i32 params:ptr
unsupported glGetUniformiv void program:u32 location:i32 params:ptr
unsupported glGetUniformuiv void program:u32 location:i32 params:ptr
auto glGetVertexAttribIiv void index:u32 pname:u32 params:out=i32=1
auto glGetVertexAttribIuiv void index:u32 pname:u32 params:out=u32=1
unsupported glGetVertexAttribPointerv void index:u32 pname:u32 pointer:ptr
auto glGetVertexAttribfv void index:u32 pname:u32 params:out=f32=sizes::vertex_attrib(pname)
auto glGetVertexAttribiv void index:u32 pname:u32 params:out=i32=sizes::vertex_attrib(pname)
auto glGetnUniformfv void program:u32 location:i32 bufSize:i32 params:out=f32=bufSize/4
auto glGetnUniformiv void program:u32 location:i32 bufSize:i32 params:out=i32=bufSize/4
auto glGetnUniformuiv void program:u32 location:i32 bufSize:i32 params:out=u32=bufSize/4
auto glHint void target:u32 mode:u32
auto glInvalidateFramebuffer void target:u32 numAttachments:i32 attachments:in=u32=numAttachments
auto glInvalidateSubFramebuffer void target:u32 numAttachments:i32 attachments:in=u32=numAttachments x:i32 y:i32 width:i32 height:i32
auto glIsBuffer u8 buffer:u32
auto glIsEnabled u8 cap:u32
auto glIsEnabledi u8 target:u32 index:u32
auto glIsFramebuffer u8 framebuffer:u32
auto glIsProgram u8 program:u32
auto glIsProgramPipeline u8 pipeline:u32
auto glIsQuery u8 id:u32
auto glIsRenderbuffer u8 renderbuffer:u32
auto glIsSampler u8 sampler:u32
auto glIsShader u8 shader:u32
auto glIsSync u8 sync:sync
auto glIsTexture u8 texture:u32
auto glIsTransformFeedback u8 id:u32
auto glIsVertexArray u8 array:u32
auto glLineWidth void width:f32
auto glLinkProgram void program:u32
manual glMapBufferRange ptr target:u32 offset:isize length:isize access:u32
auto glMemoryBarrier void barriers:u32
auto glMemoryBarrierByRegion void barriers:u32
auto glMinSampleShading void value:f32
unsupported glObjectLabel void identifier:u32 name:u32 length:i32 label:ptr
unsupported glObjectPtrLabel void ptr:ptr length:i32 label:ptr
auto glPatchParameteri void pname:u32 value:i32
auto glPauseTransformFeedback void
manual glPixelStorei void pname:u32 param:i32
auto glPolygonOffset void factor:f32 units:f32
auto glPopDebugGroup void
auto glPrimitiveBoundingBox void minX:f32 minY:f32 minZ:f32 minW:f32 maxX:f32 maxY:f32 maxZ:f32 maxW:f32
auto glProgramBinary void program:u32 binaryFormat:u32 binary:in=u8=length length:i32
auto glProgramParameteri void program:u32 pname:u32 value:i32
auto glProgramUniform1f void program:u32 location:i32 v0:f32
auto glProgramUniform1fv void program:u32 location:i32 count:i32 value:in=f32=count
auto glProgramUniform1i void program:u32 location:i32 v0:i32
auto glProgramUniform1iv void program:u32 location:i32 count:i32 value:in=i32=count
auto glProgramUniform1ui void program:u32 location:i32 v0:u32
auto glProgramUniform1uiv void program:u32 location:i32 count:i32 value:in=u32=count
auto glProgramUniform2f void program:u32 location:i32 v0:f32 v1:f32
auto glProgramUniform2fv void program:u32 location:i32 count:i32 value:in=f32=count*2
auto glProgramUniform2i void program:u32 location:i32 v0:i32 v1:i32
auto glProgramUniform2iv void program:u32 location:i32 count:i32 value:in=i32=count*2
auto glProgramUniform2ui void program:u32 location:i32 v0:u32 v1:u32
auto glProgramUniform2uiv void program:u32 location:i32 count:i32 value:in=u32=count*2
auto glProgramUniform3f void program:u32 location:i32 v0:f32 v1:f32 v2:f32
auto glProgramUniform3fv void program:u32 location:i32 count:i32 value:in=f32=count*3
auto glProgramUniform3i void program:u32 location:i32 v0:i32 v1:i32 v2:i32
auto glProgramUniform3iv void program:u32 location:i32 count:i32 value:in=i32=count*3
auto glProgramUniform3ui void program:u32 location:i32 v0:u32 v1:u32 v2:u32
auto glProgramUniform3uiv void program:u32 location:i32 count:i32 value:in=u32=count*3
auto glProgramUniform4f void program:u32 location:i32 v0:f32 v1:f32 v2:f32 v3:f32
auto glProgramUniform4fv void program:u32 location:i32 count:i32 value:in=f32=count*4
auto glProgramUniform4i void program:u32 location:i32 v0:i32 v1:i32 v2:i32 v3:i32
auto glProgramUniform4iv void program:u32 location:i32 count:i32 value:in=i32=count*4
auto glProgramUniform4ui void program:u32 location:i32 v0:u32 v1:u32 v2:u32 v3:u32
auto glProgramUniform4uiv void program:u32 location:i32 count:i32 value:in=u32=count*4
auto glProgramUniformMatrix2fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*4
auto glProgramUniformMatrix2x3fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*6
auto glProgramUniformMatrix2x4fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*8
auto glProgramUniformMatrix3fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*9
auto glProgramUniformMatrix3x2fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*6
auto glProgramUniformMatrix3x4fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*12
auto glProgramUniformMatrix4fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*16
auto glProgramUniformMatrix4x2fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*8
auto glProgramUniformMatrix4x3fv void program:u32 location:i32 count:i32 transpose:u8 value:in=f32=count*12
unsupported glPushDebugGroup void source:u32 id:u32 length:i32 message:ptr
auto glReadBuffer void src:u32
manual glReadPixels void x:i32 y:i32 width:i32 height:i32 format:u32 type_:u32 pixels:ptr
auto glReadnPixels void x:i32 y:i32 width:i32 height:i32 format:u32 type_:u32 bufSize:i32 data:out=u8=bufSize
auto glReleaseShaderCompiler void
auto glRenderbufferStorage void target:u32 internalformat:u32 width:i32 height:i32
auto glRenderbufferStorageMultisample void target:u32 samples:i32 internalformat:u32 width:i32 height:i32
auto glResumeTransformFeedback void
auto glSampleCoverage void value:f32 invert:u8
auto glSampleMaski void maskNumber:u32 mask:u32
unsupported glSamplerParameterIiv void sampler:u32 pname:u32 param:ptr
unsupported glSamplerParameterIuiv void sampler:u32 pname:u32 param:ptr
auto glSamplerParameterf void sampler:u32 pname:u32 param:f32
auto glSamplerParameterfv void sampler:u32 pname:u32 param:in=f32=sizes::tex_param(pname)
auto glSamplerParameteri void sampler:u32 pname:u32 param:i32
auto glSamplerParameteriv void sampler:u32 pname:u32 param:in=i32=sizes::tex_param(pname)
auto glScissor void x:i32 y:i32 width:i32 height:i32
auto glShaderBinary void count:i32 shaders:in=u32=count binaryFormat:u32 binary:in=u8=length length:i32
manual glShaderSource void shader:u32 count:i32 string:ptr length:in=i32=count
auto glStencilFunc void func:u32 ref_:i32 mask:u32
auto glStencilFuncSeparate void face:u32 func:u32 ref_:i32 mask:u32
auto glStencilMask void mask:u32
auto glStencilMaskSeparate void face:u32 mask:u32
auto glStencilOp void fail:u32 zfail:u32 zpass:u32
auto glStencilOpSeparate void face:u32 sfail:u32 dpfail:u32 dppass:u32
auto glTexBuffer void target:u32 internalformat:u32 buffer:u32
auto glTexBufferRange void target:u32 internalformat:u32 buffer:u32 offset:isize size:isize
manual glTexImage2D void target:u32 level:i32 internalformat:i32 width:i32 height:i32 border:i32 format:u32 type_:u32 pixels:ptr
manual glTexImage3D void target:u32 level:i32 internalformat:i32 width:i32 height:i32 depth:i32 border:i32 format:u32 type_:u32 pixels:ptr
unsupported glTexParameterIiv void target:u32 pname:u32 params:ptr
unsupported glTexParameterIuiv void target:u32 pname:u32 params:ptr
auto glTexParameterf void target:u32 pname:u32 param:f32
auto glTexParameterfv void target:u32 pname:u32 params:in=f32=sizes::tex_param(pname)
auto glTexParameteri void target:u32 pname:u32 param:i32
auto glTexParameteriv void target:u32 pname:u32 params:in=i32=sizes::tex_param(pname)
auto glTexStorage2D void target:u32 levels:i32 internalformat:u32 width:i32 height:i32
auto glTexStorage2DMultisample void target:u32 samples:i32 internalformat:u32 width:i32 height:i32 fixedsamplelocations:u8
auto glTexStorage3D void target:u32 levels:i32 internalformat:u32 width:i32 height:i32 depth:i32
auto glTexStorage3DMultisample void target:u32 samples:i32 internalformat:u32 width:i32 height:i32 depth:i32 fixedsamplelocations:u8
manual glTexSubImage2D void target:u32 level:i32 xoffset:i32 yoffset:i32 width:i32 height:i32 format:u32 type_:u32 pixels:ptr
manual glTexSubImage3D void target:u32 level:i32 xoffset:i32 yoffset:i32 zoffset:i32 width:i32 height:i32 depth:i32 format:u32 type_:u32 pixels:ptr
unsupported glTransformFeedbackVaryings void program:u32 count:i32 varyings:ptr bufferMode:u32
auto glUniform1f void location:i32 v0:f32
auto glUniform1fv void location:i32 count:i32 value:in=f32=count*1
auto glUniform1i void location:i32 v0:i32
auto glUniform1iv void location:i32 count:i32 value:in=i32=count*1
auto glUniform1ui void location:i32 v0:u32
auto glUniform1uiv void location:i32 count:i32 value:in=u32=count*1
auto glUniform2f void location:i32 v0:f32 v1:f32
auto glUniform2fv void location:i32 count:i32 value:in=f32=count*2
auto glUniform2i void location:i32 v0:i32 v1:i32
auto glUniform2iv void location:i32 count:i32 value:in=i32=count*2
auto glUniform2ui void location:i32 v0:u32 v1:u32
auto glUniform2uiv void location:i32 count:i32 value:in=u32=count*2
auto glUniform3f void location:i32 v0:f32 v1:f32 v2:f32
auto glUniform3fv void location:i32 count:i32 value:in=f32=count*3
auto glUniform3i void location:i32 v0:i32 v1:i32 v2:i32
auto glUniform3iv void location:i32 count:i32 value:in=i32=count*3
auto glUniform3ui void location:i32 v0:u32 v1:u32 v2:u32
auto glUniform3uiv void location:i32 count:i32 value:in=u32=count*3
auto glUniform4f void location:i32 v0:f32 v1:f32 v2:f32 v3:f32
auto glUniform4fv void location:i32 count:i32 value:in=f32=count*4
auto glUniform4i void location:i32 v0:i32 v1:i32 v2:i32 v3:i32
auto glUniform4iv void location:i32 count:i32 value:in=i32=count*4
auto glUniform4ui void location:i32 v0:u32 v1:u32 v2:u32 v3:u32
auto glUniform4uiv void location:i32 count:i32 value:in=u32=count*4
auto glUniformBlockBinding void program:u32 uniformBlockIndex:u32 uniformBlockBinding:u32
auto glUniformMatrix2fv void location:i32 count:i32 transpose:u8 value:in=f32=count*4
auto glUniformMatrix2x3fv void location:i32 count:i32 transpose:u8 value:in=f32=count*6
auto glUniformMatrix2x4fv void location:i32 count:i32 transpose:u8 value:in=f32=count*8
auto glUniformMatrix3fv void location:i32 count:i32 transpose:u8 value:in=f32=count*9
auto glUniformMatrix3x2fv void location:i32 count:i32 transpose:u8 value:in=f32=count*6
auto glUniformMatrix3x4fv void location:i32 count:i32 transpose:u8 value:in=f32=count*12
auto glUniformMatrix4fv void location:i32 count:i32 transpose:u8 value:in=f32=count*16
auto glUniformMatrix4x2fv void location:i32 count:i32 transpose:u8 value:in=f32=count*8
auto glUniformMatrix4x3fv void location:i32 count:i32 transpose:u8 value:in=f32=count*12
manual glUnmapBuffer u8 target:u32
auto glUseProgram void program:u32
auto glUseProgramStages void pipeline:u32 stages:u32 program:u32
auto glValidateProgram void program:u32
auto glValidateProgramPipeline void pipeline:u32
auto glVertexAttrib1f void index:u32 x:f32
auto glVertexAttrib1fv void index:u32 v:in=f32=1
auto glVertexAttrib2f void index:u32 x:f32 y:f32
auto glVertexAttrib2fv void index:u32 v:in=f32=2
auto glVertexAttrib3f void index:u32 x:f32 y:f32 z:f32
auto glVertexAttrib3fv void index:u32 v:in=f32=3
auto glVertexAttrib4f void index:u32 x:f32 y:f32 z:f32 w:f32
auto glVertexAttrib4fv void index:u32 v:in=f32=4
auto glVertexAttribBinding void attribindex:u32 bindingindex:u32
auto glVertexAttribDivisor void index:u32 divisor:u32
auto glVertexAttribFormat void attribindex:u32 size:i32 type_:u32 normalized:u8 relativeoffset:u32
auto glVertexAttribI4i void index:u32 x:i32 y:i32 z:i32 w:i32
auto glVertexAttribI4iv void index:u32 v:in=i32=4
auto glVertexAttribI4ui void index:u32 x:u32 y:u32 z:u32 w:u32
auto glVertexAttribI4uiv void index:u32 v:in=u32=4
auto glVertexAttribIFormat void attribindex:u32 size:i32 type_:u32 relativeoffset:u32
unsupported glVertexAttribIPointer void index:u32 size:i32 type_:u32 stride:i32 pointer:ptr
manual glVertexAttribPointer void index:u32 size:i32 type_:u32 normalized:u8 stride:i32 pointer:ptr
auto glVertexBindingDivisor void bindingindex:u32 divisor:u32
auto glViewport void x:i32 y:i32 width:i32 height:i32
auto glWaitSync void sync:sync flags:u32 timeout:u64
