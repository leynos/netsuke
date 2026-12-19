# Netsuke की कमांड लाइन के लिए स्थानीयकरण संसाधन।

runner.io.dyndep.retention = बनाई गई dyndep को { $path } के नीचे बनाए रखने की प्रक्रिया लागू नहीं की जा सकी।
runner.io.dyndep.alias = उत्पन्न dyndep पथ { $path } एक सांकेतिक लिंक, जंक्शन है, या निर्देशिका नहीं है; इसे वास्तविक निर्देशिका से बदलें।
runner.io.dyndep.open = उत्पन्न dyndep निर्देशिका { $path } खोलने में विफल।
runner.io.phony.inspect = आरक्षित phony स्थिति { $path } पर जाँची नहीं जा सकी।
runner.io.phony.reset = आरक्षित phony स्थिति { $path } पर साफ़ नहीं की जा सकी।
cli.about = Netsuke YAML + Jinja मैनिफ़ेस्ट को Ninja की बिल्ड योजनाओं में संकलित करता है।
cli.long_about = Netsuke YAML + Jinja मैनिफ़ेस्ट को पुनरुत्पादनीय Ninja ग्राफ़ में बदलता है और सुरक्षित डिफ़ॉल्ट मानों के साथ Ninja चलाता है।
cli.usage = { $usage }

# सामान्य विकल्पों का सहायता पाठ।
cli.flag.file.help = उपयोग की जाने वाली Netsuke मैनिफ़ेस्ट फ़ाइल का पथ।
cli.flag.directory.help = इस तरह चलाएँ मानो आरंभ इसी निर्देशिका में हुआ हो।
cli.flag.config.help = किसी विन्यास फ़ाइल का पथ, स्वतः खोज को छोड़ते हुए।
cli.flag.jobs.help = समांतर बिल्ड कार्यों की संख्या तय करें।
cli.flag.verbose.help = विस्तृत निदान लॉग और समाप्ति पर समय का सारांश सक्षम करें।
cli.flag.locale.help = कमांड लाइन के पाठ के लिए भाषा टैग (उदाहरण: en-US, hi)।
cli.flag.fetch_allow_scheme.help = fetch सहायक के लिए अतिरिक्त अनुमत URL स्कीम।
cli.flag.fetch_allow_host.help = डिफ़ॉल्ट अस्वीकृति सक्रिय होने पर अनुमत होस्ट नाम।
cli.flag.fetch_block_host.help = वे होस्ट नाम जो सदैव अवरुद्ध रहते हैं, भले ही अन्यत्र अनुमत हों।
cli.flag.fetch_default_deny.help = डिफ़ॉल्ट रूप से सभी होस्ट अस्वीकार करें; केवल घोषित सूची को अनुमति दें।
cli.flag.trust_project_fetch_policy.help = प्रोजेक्ट कॉन्फ़िगरेशन को fetch नीति की अनुमतियाँ बढ़ाने की अनुमति दें।

cli.flag.manifest_evaluation_fuel.help = हर मैनिफ़ेस्ट मूल्यांकन के लिए MiniJinja निर्देशों की सीमा तय करें।
cli.flag.manifest_fuel.help = एक मैनिफ़ेस्ट में MiniJinja निर्देशों की सीमा तय करें।
cli.flag.manifest_rendered_value_bytes.help = एक मैनिफ़ेस्ट मान में रेंडर किए गए बाइट्स की सीमा तय करें।
cli.flag.manifest_rendered_manifest_bytes.help = एक मैनिफ़ेस्ट में रेंडर किए गए कुल बाइट्स की सीमा तय करें।
cli.flag.manifest_source_bytes.help = प्रत्येक मैनिफ़ेस्ट के लिए उपयोग किए गए टेम्पलेट और मैक्रो स्रोत बाइट्स की सीमा तय करें।
cli.flag.manifest_foreach_cardinality.help = एक foreach विस्तार द्वारा संसाधित मानों की सीमा तय करें।
cli.flag.manifest_expanded_entries.help = एक मैनिफ़ेस्ट से विस्तारित लक्ष्यों और कार्रवाइयों की सीमा तय करें।
cli.flag.manifest_expanded_bytes.help = विस्तारित foreach प्रविष्टियों द्वारा रखे गए बाइट्स को सीमित करें।
cli.flag.json.help = मशीन-पठनीय JSON निर्गत करें।
cli.flag.no_input.help = संवादात्मक इनपुट कभी न पढ़ें।
cli.flag.color.help = रंगीन निर्गम की नीति (auto, always, never)।
cli.flag.emoji.help = इमोजी की नीति (auto, always, never)।
cli.flag.progress.help = प्रगति दिखाने की नीति (auto, always, never)।
cli.flag.accessibility.help = सुगम्य निर्गम की नीति (auto, on, off)।
cli.flag.default_targets.help = कोई लक्ष्य न बताए जाने पर उपयोग होने वाले डिफ़ॉल्ट बिल्ड लक्ष्य।

# उपआदेशों का विवरण।
cli.subcommand.build.about = मैनिफ़ेस्ट में परिभाषित लक्ष्यों का निर्माण करें (डिफ़ॉल्ट)।
cli.subcommand.build.long_about = माँगे गए लक्ष्यों का निर्माण करें; कोई न बताया जाए तो मैनिफ़ेस्ट के डिफ़ॉल्ट लक्ष्य लें।
cli.subcommand.clean.about = Ninja के माध्यम से बिल्ड के उत्पाद हटाएँ।
cli.subcommand.clean.long_about = एक अस्थायी Ninja फ़ाइल बनाएँ, फिर `ninja -t clean` चलाएँ।
cli.subcommand.graph.about = बिल्ड की निर्भरता ग्राफ़ निर्गत करें। डिफ़ॉल्ट प्रारूप DOT है।
cli.subcommand.graph.long_about = विश्लेषित Netsuke मैनिफ़ेस्ट को मानक बिल्ड ग्राफ़ में प्रक्षिप्त करें और उसे Graphviz DOT के रूप में लिखें, अथवा `--html` के साथ स्वतः पूर्ण HTML पृष्ठ के रूप में। फ़ाइल में लिखने हेतु `--output <फ़ाइल>` का प्रयोग करें; `-` मानक निर्गम पर लिखता है।
cli.subcommand.generate.about = Ninja चलाए बिना Ninja मैनिफ़ेस्ट बनाएँ।
cli.subcommand.generate.long_about = बनाया गया Ninja मैनिफ़ेस्ट मानक निर्गम पर लिखें, अथवा `--output` से चुनी गई फ़ाइल में।
cli.subcommand.help.about = शीर्ष-स्तरीय सहायता, या किसी नामित विषय की सहायता प्रिंट करें।
cli.subcommand.help.long_about = बिना विषय के यह `--help` से मेल खाता है। चयनित मैनिफेस्ट के लिए लक्ष्य और क्रिया सूची प्रिंट करने हेतु `help targets` का उपयोग करें।

# Help catalogue headings and markers.
cli.help.actions_heading = क्रियाएँ:
cli.help.targets_heading = लक्ष्य:
cli.help.targets.about = चयनित मैनिफेस्ट में लक्ष्यों और क्रियाओं की सूची बनाएँ।
cli.help.targets.flag.edges.help = JSON आउटपुट में निर्भरता किनारे और कच्ची रेसिपी शामिल करें।
cli.help.default_marker = डिफ़ॉल्ट
cli.help.conditional_marker = सशर्त

# build उपआदेश के विकल्पों का सहायता पाठ।
cli.subcommand.build.flag.targets.help = बनाए जाने वाले लक्ष्य (न बताए जाने पर मैनिफ़ेस्ट के डिफ़ॉल्ट लिए जाते हैं)।

# graph उपआदेश के विकल्पों का सहायता पाठ।
cli.subcommand.graph.flag.html.help = ग्राफ़ को DOT के बजाय स्वतः पूर्ण HTML पृष्ठ के रूप में प्रस्तुत करें।
cli.subcommand.graph.flag.output.help = ग्राफ़ का उत्पाद फ़ाइल में लिखें; मानक निर्गम के लिए `-` का प्रयोग करें।

# generate उपआदेश के विकल्पों का सहायता पाठ।
cli.subcommand.generate.flag.output.help = बनाया गया Ninja मैनिफ़ेस्ट मानक निर्गम के बजाय फ़ाइल में लिखें।

# कमांड लाइन की सत्यापन त्रुटियाँ।
cli.validation.jobs.invalid_number = { $value } एक मान्य संख्या नहीं है।
cli.validation.jobs.out_of_range = कार्यों की संख्या { $min } और { $max } के बीच होनी चाहिए।
cli.validation.scheme.empty = स्कीम रिक्त नहीं होनी चाहिए।
cli.validation.scheme.invalid_start = स्कीम “{ $scheme }” का आरंभ ASCII अक्षर से होना चाहिए।
cli.validation.scheme.invalid = अमान्य स्कीम: “{ $scheme }”।
cli.validation.locale.empty = भाषा टैग रिक्त नहीं होना चाहिए।
cli.validation.locale.invalid = अमान्य भाषा टैग: “{ $locale }”।
cli.validation.color.invalid = अमान्य रंग नीति: “{ $value }”। मान्य विकल्प: auto, always, never।
cli.validation.emoji.invalid = अमान्य इमोजी नीति: “{ $value }”। मान्य विकल्प: auto, always, never।
cli.validation.progress.invalid = अमान्य प्रगति नीति: “{ $value }”। मान्य विकल्प: auto, always, never।
cli.validation.accessibility.invalid = अमान्य सुगम्यता नीति: “{ $value }”। मान्य विकल्प: auto, on, off।
cli.validation.config.expected_object = कमांड लाइन के मानों का क्रमांकन किसी वस्तु में होना चाहिए था, किंतु { $value } मिला।

# Clap की त्रुटि सूचनाएँ।
clap-error-missing-argument = आवश्यक तर्क अनुपस्थित है: { $argument }
clap-error-missing-subcommand = उपआदेश अनुपस्थित है। उपलब्ध विकल्प: { $valid_subcommands }
clap-error-unknown-argument = अज्ञात तर्क: { $argument }
clap-error-invalid-value = { $argument } के लिए अमान्य मान: { $value }
clap-error-too-many-values = { $argument } के लिए अप्रत्याशित मान: { $value }
clap-error-invalid-subcommand = अज्ञात उपआदेश: { $subcommand }
# ध्यान दें: value-validation का शब्दन invalid-value से भिन्न रखा गया है ताकि
# अपने सत्यापकों की विफलता (ErrorKind::ValueValidation) और प्रकार की असंगति
# (ErrorKind::InvalidValue) में अंतर बना रहे।
clap-error-value-validation = { $argument } का सत्यापन विफल रहा: { $value }
clap-error-invalid-utf8 = एक या अधिक तर्कों में अमान्य UTF-8 पाया गया।

# चलाने के दौरान की त्रुटियाँ और संदर्भ।
runner.manifest.not_found = मैनिफ़ेस्ट “{ $manifest_name }” { $directory } में नहीं मिला।
runner.manifest.not_found.help = सुनिश्चित करें कि मैनिफ़ेस्ट मौजूद है, अथवा सही पथ के साथ `--file` दें।
runner.manifest.path_missing_name = मैनिफ़ेस्ट पथ “{ $path }” में फ़ाइल नाम नहीं है।
cli.file.non_utf8 = मैनिफ़ेस्ट पथ “{ $path }” मान्य UTF-8 नहीं है।
runner.manifest.directory_label = निर्देशिका `{ $directory }`
runner.manifest.current_directory_label = वर्तमान निर्देशिका
runner.manifest.default_not_declared = मैनिफ़ेस्ट डिफ़ॉल्ट '{ $default }' किसी घोषित क्रिया या लक्ष्य का नाम नहीं है।
runner.context.network_policy = नेटवर्क नीति नहीं बनाई जा सकी।
runner.context.load_manifest = { $path } से मैनिफ़ेस्ट नहीं लादा जा सका।
runner.context.build_graph = मैनिफ़ेस्ट से ग्राफ़ नहीं बनाया जा सका।
runner.context.generate_ninja = Ninja मैनिफ़ेस्ट नहीं बनाया जा सका।
runner.context.render_graph = ग्राफ़ का उत्पाद प्रस्तुत नहीं किया जा सका।
runner.help.targets_edges_require_json = --edges विकल्प के लिए शीर्ष स्तर पर --json आवश्यक है।
runner.ninja.spawn_failed = Ninja प्रोग्राम `{ $program }` प्रारंभ नहीं किया जा सका।
runner.ninja.spawn_failed.help = Ninja इंस्टॉल करें और सुनिश्चित करें कि `{ $program }` निष्पादन योग्य है, या NETSUKE_NINJA को किसी निष्पादन योग्य Ninja के पथ पर सेट करें।
runner.ninja.build_failed = Ninja ने बिल्ड विफलता की सूचना दी { $status }।
runner.ninja.tool_failed = Ninja टूल `{ $tool }` ने विफलता की सूचना दी { $status }।

runner.io.create_temp_file = अस्थायी Ninja फ़ाइल नहीं बनाई जा सकी।
runner.io.write_temp_ninja = अस्थायी Ninja फ़ाइल में नहीं लिखा जा सका।
runner.io.flush_temp_ninja = अस्थायी Ninja फ़ाइल का बफ़र खाली नहीं किया जा सका।
runner.io.sync_temp_ninja = अस्थायी Ninja फ़ाइल समकालिक नहीं की जा सकी।
runner.io.create_parent_dir = मूल निर्देशिका { $path } नहीं बनाई जा सकी।
runner.io.create_ninja_file = { $path } पर Ninja फ़ाइल नहीं बनाई जा सकी।
runner.io.write_ninja_file = { $path } की Ninja फ़ाइल में नहीं लिखा जा सका।
runner.io.flush_ninja_file = { $path } की Ninja फ़ाइल का बफ़र खाली नहीं किया जा सका।
runner.io.sync_ninja_file = { $path } की Ninja फ़ाइल समकालिक नहीं की जा सकी।
runner.io.open_ambient_dir = आसपास की निर्देशिका नहीं खोली जा सकी।
cli.directory.non_utf8 = कार्य निर्देशिका का पथ मान्य UTF-8 नहीं है। ({ $path })
runner.io.no_existing_ancestor = { $path } के लिए कोई विद्यमान पूर्वज निर्देशिका नहीं है।
runner.io.derive_relative_path = सापेक्ष Ninja पथ नहीं निकाला जा सका।
runner.io.non_utf8_path = UTF-8 से भिन्न पथ समर्थित नहीं हैं (पथ: { $path })।
runner.io.write_stdout = Ninja मैनिफ़ेस्ट मानक निर्गम पर नहीं लिखा जा सका।
runner.io.flush_stdout = मानक निर्गम का बफ़र खाली नहीं किया जा सका।
runner.io.dyndep.create_dir = dyndep निर्देशिका { $path } नहीं बनाई जा सकी।
runner.io.dyndep.read = { $path } पर बनाई गई dyndep फ़ाइल पढ़ी नहीं जा सकी।
runner.io.dyndep.write = { $path } पर बनाई गई dyndep फ़ाइल लिखी नहीं जा सकी।
runner.io.dyndep.rename = { $path } पर बनाई गई dyndep फ़ाइल का नाम नहीं बदला जा सका।
runner.io.dyndep.corrupt = { $path } पर बनाई गई dyndep फ़ाइल अपेक्षित सामग्री से मेल नहीं खाती; केवल उसी फ़ाइल को हटाकर फिर प्रयास करें।
runner.io.dyndep.temp_collisions = बार-बार नाम टकराने के बाद { $path } के लिए एक अद्वितीय अस्थायी dyndep फ़ाइल नहीं बनाई जा सकी।
runner.io.dyndep.too_large = { $path } पर बनाई गई dyndep फ़ाइल { $limit } बाइट की सत्यापन सीमा से बड़ी है।

# मैनिफ़ेस्ट के निदान।
manifest.parse = मैनिफ़ेस्ट का विश्लेषण विफल रहा।
manifest.schema_version.missing = [netsuke::manifest::schema_version] मैनिफ़ेस्ट में 'netsuke_version' घोषित करना आवश्यक है।
manifest.schema_version.invalid = [netsuke::manifest::schema_version] 'netsuke_version' MAJOR.MINOR.0 प्रारूप में एक सिमैंटिक-वर्ज़न रिलीज़ होना चाहिए।
manifest.schema_version.unsupported = [netsuke::manifest::schema_version] { $name } मैनिफ़ेस्ट स्कीमा { $declared } घोषित करता है, लेकिन Netsuke स्कीमा { $supported } का समर्थन करता है।
manifest.schema_version.help = बिना प्री-रिलीज़ या बिल्ड मेटाडेटा के, MAJOR.MINOR.0 प्रारूप में ठीक समर्थित स्कीमा रिलीज़ घोषित करें।
manifest.structure_error = { $name } पर मैनिफ़ेस्ट की संरचना में त्रुटि: { $details }
manifest.yaml.parse = पंक्ति { $line }, स्तंभ { $column } पर YAML विश्लेषण त्रुटि: { $details }
manifest.yaml.label = अमान्य YAML
manifest.yaml.hint.tabs = YAML टैब की अनुमति नहीं देता; अंतर्वेशन के लिए रिक्त स्थान लें।
manifest.yaml.hint.list_item = YAML सूची की मदें “-” से आरंभ होनी चाहिए और सही ढंग से अंतर्वेशित होनी चाहिए।
manifest.yaml.hint.expected_colon = यह प्रतिचित्रण की प्रविष्टि जान पड़ती है; कुंजी के बाद “:” नहीं है।
manifest.yaml.hint.mapping_values = YAML प्रतिचित्रणों में “:” के बाद कोई मान (अथवा नेस्टेड खंड) चाहिए।
manifest.yaml.hint.invalid_token = YAML टोकन अमान्य अथवा अप्रत्याशित है।
manifest.yaml.hint.escape = बैकस्लैश को एस्केप करें अथवा अमान्य एस्केप अनुक्रम हटाएँ।
manifest.env.missing = एक आवश्यक परिवेश चर निर्धारित नहीं है।
manifest.env.invalid_utf8 = एक परिवेश चर में अमान्य UTF-8 है।
manifest.env.blocked = किसी परिवेश चर तक पहुँच अवरुद्ध है।
manifest.env.args_error = [netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = env का default स्ट्रिंग होना चाहिए, { $kind } प्राप्त हुआ।
manifest.vars.not_object = मैनिफ़ेस्ट का `vars` प्रतिचित्रण अथवा वस्तु होना चाहिए।
manifest.vars.reserved_name = मैनिफ़ेस्ट की `vars` कुंजी '{ $name }' अंतर्निहित टेम्पलेट सहायक के लिए आरक्षित है; चर का नाम बदलें।
manifest.overlay.name_collision = [netsuke::manifest::overlay::collision] टेम्पलेट ओवरले '{ $name }' नामस्थान { $kind } से टकराता है; ओवरले का नाम बदलें।
manifest.read_failed = { $path } से मैनिफ़ेस्ट नहीं पढ़ा जा सका।
manifest.resolve_workspace_root = कार्यक्षेत्र की जड़ निर्धारित नहीं की जा सकी।
manifest.workspace_non_utf8 = कार्यक्षेत्र का मूल पथ “{ $path }” मान्य UTF-8 नहीं है।
manifest.path_non_utf8 = मैनिफ़ेस्ट “{ $manifest }” का पथ मान्य UTF-8 नहीं है: { $path }।
manifest.path_missing_name = मैनिफ़ेस्ट पथ “{ $path }” में फ़ाइल नाम नहीं है।
manifest.open_workspace_failed = मैनिफ़ेस्ट { $manifest } के लिए कार्यक्षेत्र { $workspace } नहीं खोला जा सका।
manifest.foreach.not_iterable = `foreach` व्यंजक पुनरावृत्त नहीं किया जा सकता।
manifest.foreach.serialise_item = `foreach` की मद का क्रमांकन नहीं हो सका।
manifest.when.empty = `when` व्यंजक रिक्त नहीं होना चाहिए।
manifest.when.eval_error = `when` व्यंजक “{ $expr }” का मूल्यांकन नहीं हो सका।
manifest.when.template_error = `when` टेम्पलेट “{ $expr }” प्रस्तुत नहीं किया जा सका।
manifest.target.vars_not_object = लक्ष्य का `vars` वस्तु होना चाहिए, किंतु { $value } मिला।
manifest.vars.entry_not_object = मैनिफ़ेस्ट की `vars` प्रविष्टि वस्तु होनी चाहिए।
manifest.field_not_string = क्षेत्र “{ $field }” स्ट्रिंग होना चाहिए।
manifest.expression.parse_error = { $name } व्यंजक का विश्लेषण नहीं हो सका।
manifest.expression.eval_error = { $name } व्यंजक का मूल्यांकन नहीं हो सका।

# मैनिफ़ेस्ट के मैक्रो संबंधी निदान।
manifest.macro.signature_missing_identifier = मैक्रो के हस्ताक्षर में पहचानकर्ता नहीं है।
manifest.macro.signature_missing_params = मैक्रो के हस्ताक्षर में प्राचल नहीं हैं।
manifest.macro.compile_failed = मैक्रो { $name } संकलित नहीं हो सका।
manifest.macro.sequence_invalid = मैक्रो नामों से टेम्पलेट तक के प्रतिचित्रण के रूप में परिभाषित होने चाहिए।
manifest.macro.register_failed = मैनिफ़ेस्ट के मैक्रो पंजीकृत नहीं हो सके।
manifest.macro.not_initialised = मैक्रो का परिवेश आरंभीकृत नहीं है।
manifest.macro.caller_invalid = मैक्रो का आह्वानकर्ता स्ट्रिंग होना चाहिए।
manifest.macro.template_load_failed = मैक्रो का टेम्पलेट नहीं लादा जा सका।
manifest.macro.init_failed = मैक्रो का परिवेश आरंभीकृत नहीं हो सका।
manifest.macro.missing = मैक्रो { $name } अनुपस्थित है।
manifest.macro.call_block_order_hint = एक कॉल ब्लॉक वैश्विक मैक्रो फ़ॉलबैक तक पहुँच गया। बाद में परिभाषित किए गए कॉल किए गए मैक्रो को कॉल करने वाले मैक्रो से पहले ले जाएँ। पुनः क्रमित करना `when` अभिव्यक्ति से पहुँचे कॉल ब्लॉक को ठीक नहीं कर सकता; उस पथ पर इससे बचें।

# मैनिफ़ेस्ट की glob त्रुटियाँ।
manifest.glob.unmatched_brace = अमान्य glob प्रतिरूप “{ $pattern }”: स्थान { $position } पर “{ $character }” का युग्म नहीं है।
manifest.glob.invalid_pattern = अमान्य glob प्रतिरूप “{ $pattern }”: { $detail }।
manifest.glob.unknown_pattern_error = अज्ञात प्रतिरूप त्रुटि।
manifest.glob.io_failed = “{ $pattern }” के लिए glob विफल रहा: { $detail }।
manifest.glob.unknown_io_error = अज्ञात इनपुट/आउटपुट त्रुटि।
manifest.command_list_empty = “command” फ़ील्ड रिक्त नहीं होना चाहिए: कोई कमांड स्ट्रिंग या ग़ैर-रिक्त सूची दें।
manifest.command_isolation_recipe = 'command_isolation' फ़ील्ड के लिए कमांड-सूची वाली रेसिपी आवश्यक है।
manifest.command_isolation_scalar = 'command_isolation: isolated' के लिए कमांड सूची आवश्यक है।
manifest.console_dependency_only = केवल निर्भरताएँ बताने वाली प्रविष्टियाँ कंसोल पूल का चयन नहीं कर सकतीं।

# मध्यवर्ती निरूपण की त्रुटियाँ।
ir.rule_not_found = लक्ष्य “{ $target }” जिस नियम “{ $rule }” का संदर्भ देता है वह नहीं मिला।
ir.multiple_rules = लक्ष्य “{ $target }” को ठीक एक नियम का संदर्भ देना चाहिए, किंतु { $rules } मिला।
ir.multiple_rules_truncated = लक्ष्य “{ $target }” को ठीक एक नियम का संदर्भ देना चाहिए, किंतु { $rules } मिले; { $omitted ->
    [one] { $omitted } अतिरिक्त नाम भी मिला।
   *[other] { $omitted } अतिरिक्त नाम भी मिले।
}
ir.empty_rule = लक्ष्य “{ $target }” को किसी नियम का संदर्भ देना चाहिए।
ir.duplicate_outputs = दोहरे निर्गम मिले: { $outputs }।
ir.circular_dependency = चक्रीय निर्भरता मिली: { $cycle }।
ir.action_serialisation = क्रिया का क्रमांकन नहीं हो सका: { $details }।
ir.invalid_command = आदेश में अमान्य प्रक्षेपण: { $reason }।
ir.invalid_command_reason.marker_in_protected_region = शेल के सुरक्षित क्षेत्र में रेसिपी चिह्न
ir.invalid_command_reason.marker_in_here_string = PowerShell here-string में रेसिपी चिह्न
ir.invalid_command_reason.marker_in_raw_argument = नेटिव कमांड के अपरिष्कृत आर्ग्युमेंट में रेसिपी चिह्न
ir.invalid_command_reason.escape_before_marker = रेसिपी चिह्न से पहले एस्केप अनुक्रम
ir.invalid_command_reason.unsupported_marker_position = स्रोत में असमर्थित स्थान पर रेसिपी चिह्न
ir.invalid_command_reason.unmatched_backtick = बिना जोड़ी का बैकटिक
ir.invalid_command_reason.unparseable_command = पार्स न किया जा सकने वाला शेल सिंटैक्स
ir.invalid_command_reason.ambiguous_ansi_c_quote = एस्केप युक्त ANSI-C उद्धृत स्ट्रिंग
ir.heredoc_delimiter_reason.missing_delimiter = असमर्थित heredoc सीमांकक सिंटैक्स: सीमांकक अनुपस्थित
ir.heredoc_delimiter_reason.unclosed_quote = असमर्थित heredoc सीमांकक सिंटैक्स: बंद न किया गया उद्धरण चिह्न
ir.heredoc_delimiter_reason.trailing_backslash = असमर्थित heredoc सीमांकक सिंटैक्स: अंत में बैकस्लैश
ir.heredoc_delimiter_reason.line_continuation = असमर्थित heredoc सीमांकक सिंटैक्स: पंक्ति निरंतरता
ir.heredoc_delimiter_reason.unsupported_expansion = असमर्थित heredoc सीमांकक सिंटैक्स: विस्तार
ir.heredoc_delimiter_reason.unsupported_command_substitution = असमर्थित heredoc सीमांकक सिंटैक्स: कमांड प्रतिस्थापन
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = असमर्थित heredoc सीमांकक सिंटैक्स: रेंडर किया गया सीमांकक
ir.heredoc_boundary_reason.foreign_frame = असमर्थित heredoc सीमा: घोषणा और कमांड पंक्ति अलग-अलग क्षेत्रों में हैं
ir.heredoc_boundary_reason.backtick_newline = असमर्थित heredoc सीमा: कमांड प्रतिस्थापन में नई पंक्ति
ir.heredoc_boundary_reason.arithmetic_newline = असमर्थित heredoc सीमा: अंकगणितीय विस्तार में नई पंक्ति
ir.heredoc_boundary_reason.parameter_expansion_newline = असमर्थित heredoc सीमा: पैरामीटर विस्तार में नई पंक्ति
ir.unplaced_case = असमर्थित कमांड प्रतिस्थापन: मान्य कमांड स्थिति के बाहर 'case' (इसे प्रतिस्थापन में पहले, विभाजक के बाद या ब्रेस समूह के आरंभ में लिखें)।
ir.ambiguous_substitution_boundary = वर्ण { $position } पर अस्पष्ट कमांड प्रतिस्थापन सीमा; प्रतिस्थापन के समापन कोष्ठक को अगले '#' से अलग करें।
ir.unfinished_power_shell_region = PowerShell कमांड-सूची प्रविष्टि { $entry } { $region } के भीतर समाप्त होती है; क्षेत्र को बंद करें या प्रविष्टि को अगली के साथ मिलाएँ।
ir.recipe_expansion_budget_exceeded = रेसिपी विस्तार मैनिफ़ेस्ट बाइट बजट की सीमा { $limit } से अधिक हो गया।

# Ninja निर्माण की त्रुटियाँ।
ninja_gen.missing_action = किसी बिल्ड किनारे द्वारा संदर्भित क्रिया “{ $id }” अनुपस्थित है।
ninja_gen.invalid_action_id = क्रिया पहचानकर्ता '{ $id }' मान्य Ninja नियम नाम नहीं है; पहचानकर्ता रिक्त नहीं होने चाहिए और केवल ASCII अक्षर, अंक तथा '_', '.' और '-' का उपयोग करने चाहिए।
ninja_gen.reserved_action_id = क्रिया पहचानकर्ता '{ $id }' Ninja के अंतर्निहित नियम का नाम है; कोई भिन्न क्रिया कुंजी चुनें।
ninja_gen.console_dependency_only = बिल्ड किनारा ‘{ $output }’ कंसोल पूल नहीं चुन सकता, क्योंकि इसकी क्रिया केवल निर्भरताएँ बताती है।
ninja_gen.console_pool_conflict = बिल्ड किनारा ‘{ $output }’ कंसोल पूल चुनता है, लेकिन इसकी क्रिया कस्टम पूल ‘{ $pool }’ का अनुरोध करती है।
ninja_gen.format = Ninja मैनिफ़ेस्ट का निर्गम स्वरूपित नहीं किया जा सका।
ninja_gen.dyndep_files_required = इस बिल्ड के लिए जनरेट किया गया Ninja बंडल आवश्यक है; dyndep फ़ाइलों को मूर्त रूप देने के लिए `netsuke build`, `netsuke clean` या `netsuke generate` का उपयोग करें।
ninja_gen.reserved_output_path = पथ '{ $path }' Netsuke की उत्पन्न बिल्ड स्थिति के लिए आरक्षित है।
ninja_gen.unsupported_path_character = पथ '{ $path }' में असमर्थित Ninja पथ वर्ण '{ $character }' है।
ninja_gen.progress.inline = निर्माण { $name }
ninja_gen.progress.command_list = { $count ->
    [one] निर्माण { $name } ({ $count } कमांड)
   *[other] निर्माण { $name } ({ $count } कमांड)
}

# होस्ट प्रतिरूपों का सत्यापन।
host_pattern.empty = होस्ट प्रतिरूप रिक्त नहीं होना चाहिए।
host_pattern.contains_scheme = होस्ट प्रतिरूप “{ $pattern }” में URL स्कीम नहीं होनी चाहिए।
host_pattern.contains_slash = होस्ट प्रतिरूप “{ $pattern }” में “/” नहीं होना चाहिए।
host_pattern.missing_suffix = होस्ट प्रतिरूप “{ $pattern }” में “*.” के बाद प्रत्यय होना चाहिए।
host_pattern.empty_label = होस्ट प्रतिरूप “{ $pattern }” में रिक्त लेबल है।
host_pattern.invalid_chars = होस्ट प्रतिरूप “{ $pattern }” में अमान्य वर्ण हैं।
host_pattern.invalid_label_edge = होस्ट प्रतिरूप “{ $pattern }” के लेबल “-” से आरंभ अथवा समाप्त नहीं होने चाहिए।
host_pattern.label_too_long = होस्ट प्रतिरूप “{ $pattern }” में 63 वर्णों से लंबा लेबल है।
host_pattern.too_long = होस्ट प्रतिरूप “{ $pattern }” 255 वर्णों की सीमा से अधिक है।

# नेटवर्क नीति।
network_policy.scheme.empty = स्कीम रिक्त नहीं होनी चाहिए।
network_policy.scheme.invalid = स्कीम “{ $scheme }” में अमान्य वर्ण हैं।
network_policy.allowlist.empty = अनुमत होस्ट की सूची रिक्त नहीं होनी चाहिए।
network_policy.scheme.not_allowed = स्कीम “{ $scheme }” अनुमत नहीं है।
network_policy.missing_host = URL में होस्ट नहीं है।
network_policy.host.blocked = होस्ट “{ $host }” नीति द्वारा अवरुद्ध है।
network_policy.host.not_allowlisted = होस्ट “{ $host }” अनुमत सूची में नहीं है।

# मानक पुस्तकालय का विन्यास।
stdlib.config.default_fetch_cache_invalid = fetch कैश का डिफ़ॉल्ट पथ सापेक्ष होना चाहिए।
stdlib.config.default_which_cache_invalid = which कैश की डिफ़ॉल्ट क्षमता धनात्मक होनी चाहिए।
stdlib.config.workspace_root_absolute = कार्यक्षेत्र का मूल पथ निरपेक्ष होना चाहिए।
stdlib.config.file_read_limit_positive = फ़ाइल पठन सीमा धनात्मक होनी चाहिए।
stdlib.config.fetch_response_limit_positive = fetch की अनुक्रिया सीमा धनात्मक होनी चाहिए।
stdlib.config.command_output_limit_positive = आदेश के निर्गम को संचित करने की सीमा धनात्मक होनी चाहिए।
stdlib.config.command_stream_limit_positive = आदेशों की धारा सीमा धनात्मक होनी चाहिए।
stdlib.config.which_cache_capacity_positive = which कैश की क्षमता धनात्मक होनी चाहिए।
stdlib.config.skip_dir_empty = छोड़ी जाने वाली निर्देशिकाओं की प्रविष्टियाँ रिक्त नहीं होनी चाहिए।
stdlib.config.skip_dir_navigation = छोड़ी जाने वाली निर्देशिकाओं की प्रविष्टियों में “..” नहीं होना चाहिए।
stdlib.config.skip_dir_separator = छोड़ी जाने वाली निर्देशिकाओं की प्रविष्टियों में पथ विभाजक नहीं होने चाहिए।
stdlib.config.fetch_cache_empty = fetch कैश का पथ रिक्त नहीं होना चाहिए।
stdlib.config.fetch_cache_not_relative = fetch कैश का पथ सापेक्ष होना चाहिए, किंतु { $path } मिला।
stdlib.config.fetch_cache_escapes = fetch कैश का पथ कार्यक्षेत्र से बाहर नहीं जाना चाहिए: { $path }।
stdlib.config.open_workspace_root = वर्तमान निर्देशिका को stdlib कार्यक्षेत्र की जड़ के रूप में नहीं खोला जा सका।
stdlib.config.resolve_cwd = वर्तमान निर्देशिका को stdlib कार्यक्षेत्र की जड़ के रूप में निर्धारित नहीं किया जा सका।
stdlib.config.cwd_non_utf8 = वर्तमान निर्देशिका में ऐसे अंश हैं जो UTF-8 नहीं हैं: { $path }।

# fetch सहायक के निदान।
stdlib.fetch.url_invalid = अमान्य URL “{ $url }”: { $details }।
stdlib.fetch.disallowed = URL “{ $url }” अनुमत नहीं है: { $details }।
stdlib.fetch.failed = “{ $url }” प्राप्त नहीं किया जा सका: { $details }।
stdlib.fetch.redirect_loop = “{ $url }” को प्राप्त करते समय रीडायरेक्ट लूप मिला।
stdlib.fetch.redirect_limit_exceeded = “{ $url }” को प्राप्त करते समय रीडायरेक्ट की सीमा { $limit } पार हो गई।
stdlib.fetch.redirect_location_invalid = “{ $url }” से प्राप्त रीडायरेक्ट स्थान “{ $location }” अमान्य है: { $details }।
stdlib.fetch.redirect_disallowed = रीडायरेक्ट URL “{ $url }” अनुमत नहीं है: { $details }।
stdlib.fetch.redirect_location_missing = “{ $url }” से प्राप्त रीडायरेक्ट अनुक्रिया में Location हेडर नहीं था।
stdlib.fetch.cache_read_failed = कैश प्रविष्टि “{ $name }” नहीं पढ़ी जा सकी: { $details }।
stdlib.fetch.cache_open_failed = कैश प्रविष्टि “{ $name }” नहीं खोली जा सकी: { $details }।
stdlib.fetch.response_read_failed = “{ $url }” से अनुक्रिया नहीं पढ़ी जा सकी: { $details }।
stdlib.fetch.response_buffer_overflow = “{ $url }” पढ़ते समय बफ़र भर गया।
stdlib.fetch.cache_write_failed = “{ $url }” के लिए कैश नहीं लिखा जा सका: { $details }।
stdlib.fetch.response_limit_exceeded = “{ $url }” से आई अनुक्रिया { $limit } बाइट की सीमा से अधिक थी।
stdlib.fetch.cache_limit_exceeded = कैश में रखी अनुक्रिया “{ $name }” { $limit } बाइट की सीमा से अधिक थी।
stdlib.fetch.io_failed = { $path } पर क्रिया “{ $action }” विफल रही: { $details }।
stdlib.fetch.action.sync_cache = fetch कैश का समकालन
stdlib.fetch.action.create_cache_dir = fetch कैश निर्देशिका का निर्माण
stdlib.fetch.action.open_cache_dir = fetch कैश निर्देशिका को खोलना
stdlib.fetch.action.stat_cache = fetch कैश प्रविष्टि का विवरण पढ़ना
stdlib.fetch.action.open_cache_entry = fetch कैश प्रविष्टि को खोलना

# आदेश सहायक के निदान।
stdlib.command.location = टेम्पलेट “{ $template }” में आदेश “{ $command }”
stdlib.command.spawn_failed = { $location } आरंभ नहीं किया जा सका: { $details }।
stdlib.command.io_failed = { $location } विफल रहा: { $details }।
stdlib.command.closed_input_early = आदेश को लिखना पूरा होने से पहले ही इनपुट बंद हो गया।
stdlib.command.broken_pipe = { $location } चलाते समय पाइप टूट गया: { $details }।
stdlib.command.terminated_by_signal = { $location } संकेत द्वारा समाप्त हुआ।
stdlib.command.exited_with_status = { $location } स्थिति { $status } के साथ समाप्त हुआ।
stdlib.command.output_limit_exceeded = { $location } ने { $stream } के लिए { $mode } की { $limit } बाइट सीमा पार कर दी।
stdlib.command.timeout = { $location } { $seconds } सेकंड की समय सीमा से आगे चला गया।
stdlib.command.exit_status_suffix = (निकास स्थिति { $status })
stdlib.command.signal_suffix = (संकेत द्वारा समाप्त)
stdlib.command.shell.empty = शेल आदेश रिक्त नहीं होना चाहिए।
stdlib.command.grep.empty_pattern = grep का प्रतिरूप रिक्त नहीं होना चाहिए।
stdlib.command.grep.flags_not_string = grep के फ़्लैग स्ट्रिंग होने चाहिए।
stdlib.command.quote.invalid = { $arg } को उद्धरण चिह्नों में नहीं रखा जा सका: { $details }।
stdlib.command.quote.line_break = गाड़ी वापसी अथवा पंक्ति परिवर्तन वाले तर्कों को सुरक्षित रूप से उद्धृत नहीं किया जा सकता।
stdlib.command.input_undefined = इनपुट का मान अपरिभाषित है।
stdlib.command.tempfile.root_required = आदेश की अस्थायी फ़ाइलें बनाने के लिए कार्यक्षेत्र की जड़ चाहिए।
stdlib.command.tempfile.create_failed = आदेश की अस्थायी फ़ाइल नहीं बनाई जा सकी: { $details }।
stdlib.command.options.invalid_utf8 = आदेश के विकल्प की कुंजी मान्य UTF-8 होनी चाहिए।
stdlib.command.option.mode_not_string = निर्गम का ढंग स्ट्रिंग होना चाहिए।
stdlib.command.options.invalid_type = आदेश के विकल्प वस्तु होने चाहिए।
stdlib.command.output.mode_unsupported = असमर्थित निर्गम ढंग: “{ $mode }”।
stdlib.command.output.mode.capture = संचयन
stdlib.command.output.mode.streaming = धारा
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = [netsuke::jinja::test_mode::unavailable] `netsuke test` के अंतर्गत { $operation } उपलब्ध नहीं है।


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = [netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = [netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = shell_quote ने एक स्ट्रिंग की अपेक्षा की, किंतु { $kind } प्राप्त हुआ।
stdlib.shell.quote.control_character = शून्य बाइट, गाड़ी वापसी या पंक्ति परिवर्तन वाले मान को उद्धृत नहीं किया जा सकता।
stdlib.shell.dialect_invalid = अज्ञात शेल बोली { $dialect }; इनमें से एक अपेक्षित थी: { $accepted }।
stdlib.shell.dialect_not_string = shell का dialect विकल्प स्ट्रिंग होना चाहिए, { $kind } प्राप्त हुआ।
stdlib.shell.join.not_sequence = shell_join ने अनुक्रम की अपेक्षा की, किंतु { $kind } प्राप्त हुआ।
stdlib.shell.join.item_not_string = shell_join का आइटम { $index } { $kind } है, स्ट्रिंग नहीं।
stdlib.shell.join.limit = [netsuke::jinja::shell::join_limit] shell_join आइटम { $index } पर { $limit } बाइट की एन्कोडेड आउटपुट सीमा से अधिक हो जाएगा। जोड़े गए अनुक्रम को छोटा करें।
stdlib.shell.positional_option = { $filter } अपने विकल्प कीवर्ड के रूप में लेता है; { $example } लिखें।

# पथ सहायक के निदान।
stdlib.path.io.failed = { $path } पर क्रिया “{ $action }” विफल रही ({ $label })।
stdlib.path.io.failed_with_detail = { $path } पर क्रिया “{ $action }” विफल रही: { $detail }।
stdlib.path.io.failed_with_label_and_detail = { $path } पर क्रिया “{ $action }” विफल रही ({ $label }): { $detail }।
stdlib.path.io.not_found = नहीं मिला
stdlib.path.io.permission_denied = अनुमति अस्वीकृत
stdlib.path.io.already_exists = पहले से विद्यमान
stdlib.path.io.invalid_input = अमान्य इनपुट
stdlib.path.io.invalid_data = अमान्य आँकड़े
stdlib.path.io.timed_out = समय समाप्त
stdlib.path.io.interrupted = बाधित
stdlib.path.io.would_block = अवरोध उत्पन्न करता
stdlib.path.io.write_zero = शून्य बाइट लिखे गए
stdlib.path.io.unexpected_eof = फ़ाइल का अप्रत्याशित अंत
stdlib.path.io.broken_pipe = टूटा हुआ पाइप
stdlib.path.io.connection_refused = संबंध अस्वीकृत
stdlib.path.io.connection_reset = संबंध पुनःस्थापित
stdlib.path.io.connection_aborted = संबंध विफल
stdlib.path.io.not_connected = संबंध नहीं है
stdlib.path.io.addr_in_use = पता पहले से प्रयोग में है
stdlib.path.io.addr_not_available = पता उपलब्ध नहीं है
stdlib.path.io.out_of_memory = स्मृति समाप्त
stdlib.path.io.unsupported = असमर्थित
stdlib.path.io.file_too_large = फ़ाइल बहुत बड़ी है
stdlib.path.io.resource_busy = संसाधन व्यस्त है
stdlib.path.io.executable_busy = निष्पादनीय फ़ाइल व्यस्त है
stdlib.path.io.deadlock = गतिरोध
stdlib.path.io.crosses_devices = उपकरणों की सीमा पार करता है
stdlib.path.io.too_many_links = बहुत अधिक कड़ियाँ
stdlib.path.io.invalid_filename = अमान्य फ़ाइल नाम
stdlib.path.io.arg_list_too_long = तर्कों की सूची बहुत लंबी है
stdlib.path.io.stale_handle = बासी नेटवर्क फ़ाइल हैंडल
stdlib.path.io.storage_full = भंडारण भर गया
stdlib.path.io.not_seekable = स्थान निर्धारण संभव नहीं
stdlib.path.io.network_down = नेटवर्क बंद है
stdlib.path.io.network_unreachable = नेटवर्क तक पहुँच नहीं
stdlib.path.io.host_unreachable = होस्ट तक पहुँच नहीं
stdlib.path.io.other = इनपुट/आउटपुट त्रुटि
stdlib.path.action.canonicalize = मानकीकरण
stdlib.path.action.open_directory = निर्देशिका खोलना
stdlib.path.action.stat = विवरण पढ़ना
stdlib.path.action.read = पढ़ना
stdlib.path.action.open_file = फ़ाइल खोलना
stdlib.path.with_suffix.empty_separator = with_suffix को अरिक्त विभाजक चाहिए।
stdlib.path.relative_to.mismatch = { $path } { $root } के सापेक्ष नहीं है।
stdlib.path.expanduser.unsupported = किसी विशेष उपयोक्ता के लिए ~ का विस्तार समर्थित नहीं है।
stdlib.path.expanduser.no_home = ~ का विस्तार नहीं हो सकता: गृह निर्देशिका का कोई परिवेश चर निर्धारित नहीं है।
stdlib.path.contents.file_too_large = फ़ाइल “{ $path }” { $limit } बाइट की पठन सीमा से अधिक थी।
stdlib.path.contents.not_regular_file = फ़ाइल “{ $path }” नियमित फ़ाइल नहीं है।
stdlib.path.contents.outside_workspace = फ़ाइल “{ $path }” कार्यक्षेत्र से बाहर है; फ़ाइल-पढ़ने वाले फ़िल्टर केवल कॉन्फ़िगर किए गए कार्यक्षेत्र रूट के भीतर पढ़ते हैं।
stdlib.path.contents.unsupported_encoding = असमर्थित कूटलेखन: “{ $encoding }”।
stdlib.path.contents.utf8_decoder_stalled = “{ $path }” को UTF-8 के रूप में डिकोड नहीं किया जा सका: डिकोडर रुक गया।
stdlib.path.hash.unsupported_algorithm = असमर्थित हैश कलनविधि: “{ $algorithm }”।
stdlib.path.hash.unsupported_algorithm_legacy = असमर्थित हैश कलनविधि: “{ $algorithm }” (“{ $feature }” सुविधा सक्षम करें)।

# संग्रह सहायकों के निदान।
stdlib.collections.flatten.expected_sequence = flatten को अनुक्रम की मदें अपेक्षित थीं, किंतु { $kind } मिला।
stdlib.collections.flatten.depth_limit = flatten ने { $limit } की नेस्टिंग गहराई सीमा पार की।
stdlib.collections.flatten.item_limit = flatten ने { $limit } बनाए रखे गए आइटम की सीमा पार की।
stdlib.collections.flatten.visit_limit = flatten ने { $limit } आइटम की ट्रैवर्सल सीमा पार की।
stdlib.collections.compact.not_sequence = compact को अनुक्रम अपेक्षित था, किंतु { $kind } मिला।
stdlib.collections.group_by.empty_attribute = group_by को अरिक्त गुण चाहिए।
stdlib.collections.group_by.unresolved = group_by { $kind } प्रकार की मद पर “{ $attr }” नहीं खोज सका।
stdlib.collections.key.invalid_value = { $filter } ने एक ऐसा मान अस्वीकार किया जिसे इंजन ने अमान्य चिह्नित किया है।
stdlib.collections.key.occurrence_limit = { $filter } ने एक कुंजी अस्वीकार की क्योंकि { $limit } मान घटनाओं का संरचनात्मक हैशिंग कोटा समाप्त हो गया है।
stdlib.collections.key.depth_limit = { $filter } ने { $limit } स्तरों से अधिक गहराई में नेस्टेड कुंजी अस्वीकार की।
stdlib.collections.key.byte_limit = { $filter } ने एक कुंजी अस्वीकार की क्योंकि { $limit } बाइट का संरचनात्मक हैशिंग कोटा समाप्त हो गया है।

# समय सहायकों के निदान।
stdlib.time.offset.invalid = now का विचलन “{ $offset }” अमान्य है: “+HH:MM[:SS]” अथवा “Z” अपेक्षित था।
stdlib.time.timedelta.overflow = { $component } जोड़ते समय timedelta भर गया।
stdlib.time.label.weeks = सप्ताह
stdlib.time.label.days = दिन
stdlib.time.label.hours = घंटे
stdlib.time.label.minutes = मिनट
stdlib.time.label.seconds = सेकंड
stdlib.time.label.milliseconds = मिलीसेकंड
stdlib.time.label.microseconds = माइक्रोसेकंड
stdlib.time.label.nanoseconds = नैनोसेकंड

# which सहायक के निदान।
stdlib.which.not_found = [netsuke::jinja::which::not_found] PATH की { $count } प्रविष्टियाँ जाँचने पर भी आदेश “{ $command }” नहीं मिला। झलक: { $preview }
stdlib.which.not_found.hint.cwd_auto = auto मोड केवल PATH में स्पष्ट रूप से नामित निर्देशिकाओं में खोजता है।
stdlib.which.not_found.hint.cwd_always = always मोड पहले वर्तमान निर्देशिका में और फिर PATH में स्पष्ट रूप से नामित निर्देशिकाओं में खोजता है।
stdlib.which.not_found.hint.workspace = कार्यस्थान वृक्ष में पुनरावर्ती खोज के लिए cwd_mode="workspace-recursive" का उपयोग करें।
stdlib.which.direct_not_found = [netsuke::jinja::which::not_found] “{ $path }” पर आदेश “{ $command }” अनुपस्थित है अथवा निष्पादनीय नहीं है।
stdlib.which.args_error = [netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = <रिक्त>
stdlib.which.path_entry.non_utf8 = PATH की { $index }वीं प्रविष्टि में ऐसे वर्ण हैं जो UTF-8 नहीं हैं; Netsuke को UTF-8 पथ चाहिए।
stdlib.which.command.empty = which को अरिक्त स्ट्रिंग चाहिए।
stdlib.which.cwd_mode.invalid = cwd_mode 'auto', 'always', 'never' या 'workspace-recursive' होना चाहिए; '{ $mode }' मिला।
stdlib.which.cwd.resolve_failed = वर्तमान निर्देशिका निर्धारित नहीं की जा सकी: { $details }।
stdlib.which.cwd.non_utf8 = वर्तमान निर्देशिका में ऐसे अंश हैं जो UTF-8 नहीं हैं।
stdlib.which.canonicalize_failed = “{ $path }” का मानकीकरण नहीं हो सका: { $details }।
stdlib.which.is_executable = यह जाँचा नहीं जा सका कि “{ $path }” निष्पादनीय है या नहीं: { $details }।
stdlib.which.canonicalize_non_utf8 = मानक पथ में ऐसे अंश हैं जो UTF-8 नहीं हैं।
stdlib.which.workspace_non_utf8 = आदेश “{ $command }” को हल करते समय कार्यक्षेत्र के पथ में ऐसे अंश हैं जो UTF-8 नहीं हैं: { $path }।
stdlib.which.walkdir_error = आदेश हल करते समय कार्यक्षेत्र में भ्रमण के दौरान त्रुटि: { $details }।

# मानक पुस्तकालय का पंजीकरण।
stdlib.register.open_dir = stdlib के पंजीकरण हेतु वर्तमान निर्देशिका नहीं खोली जा सकी।
stdlib.register.resolve_dir = stdlib के पंजीकरण हेतु वर्तमान निर्देशिका निर्धारित नहीं की जा सकी।
stdlib.register.dir_non_utf8 = वर्तमान निर्देशिका में ऐसे अंश हैं जो UTF-8 नहीं हैं: { $path }।

# सुगम्य निर्गम ढंग के लिए स्थिति सूचना।
status.state.pending = प्रतीक्षारत
status.state.running = प्रगति पर
status.state.done = पूर्ण
status.state.failed = विफल
status.stage.label = चरण { $current }/{ $total }: { $description }
status.stage.summary = [{ $state }] { $label }
status.stage.summary_with_task = [{ $state }] { $label } ({ $task_progress })
status.task.progress_label = कार्य { $current }/{ $total }
status.task.progress_update = { $task }: { $description }
status.stage.manifest_ingestion = मैनिफ़ेस्ट फ़ाइल पढ़ी जा रही है
status.stage.initial_yaml_parsing = YAML दस्तावेज़ का विश्लेषण हो रहा है
status.stage.template_expansion = टेम्पलेट निर्देशों का विस्तार हो रहा है
status.stage.final_rendering = मैनिफ़ेस्ट के मानों का विक्रमांकन और प्रस्तुतीकरण हो रहा है
status.stage.ir_generation_validation = निर्भरता ग्राफ़ बनाया और जाँचा जा रहा है
status.stage.ninja_synthesis = Ninja की बिल्ड योजना बनाई जा रही है
status.stage.ninja_synthesis_execute = Ninja की योजना बनाकर { $tool } चलाया जा रहा है
status.stage.graph_rendering = ग्राफ़ का उत्पाद प्रस्तुत किया जा रहा है
status.stage.graph_rendering_with_tool = { $tool } प्रस्तुत किया जा रहा है
status.complete = { $tool }: पूर्ण।
status.timing.summary_header = चरणवार समय का सारांश:
status.timing.stage_line = - { $label }: { $duration }
status.timing.total_line = संपूर्ण शृंखला का कुल समय: { $duration }
status.tool.build = निर्माण
status.tool.clean = सफ़ाई
status.tool.graph = ग्राफ़
status.tool.graph_html = ग्राफ़ (HTML)
status.tool.generate = उत्पादन
status.tool.help_targets = लक्ष्य सहायता

# ग्राफ़ के HTML प्रस्तुतीकरण के पाठ।
graph.html.title = Netsuke का बिल्ड ग्राफ़
graph.html.heading = Netsuke का बिल्ड ग्राफ़
graph.html.description = Netsuke द्वारा प्रस्तुत बिल्ड ग्राफ़
graph.html.outline.summary = लक्ष्य और निर्भरताएँ (पाठ रूपरेखा)
graph.html.outline.no_inputs = कोई इनपुट नहीं
graph.html.noscript.notice = JavaScript निष्क्रिय है। ऊपर की पाठ रूपरेखा ही पूरा ग्राफ़ है; उसके बाद DOT स्रोत है।
graph.projection.edge_budget_exceeded = ग्राफ़ प्रक्षेपण को { $required } निर्भरता-से-आउटपुट किनारों की आवश्यकता है, लेकिन सीमा { $limit } है।
graph.projection.byte_budget_exceeded = ग्राफ़ प्रक्षेपण को लगभग { $required } बाइट्स की आवश्यकता है, लेकिन सीमा { $limit } है।
graph.projection.reference_budget_exceeded = ग्राफ़ प्रक्षेपण को { $required } नोड या डिफ़ॉल्ट-लक्ष्य संदर्भों की आवश्यकता है, लेकिन सीमा { $limit } है।
graph.render.budget_exceeded = रेंडर किए गए ग्राफ़ आर्टिफ़ैक्ट को कम से कम { $required } बाइट चाहिए, लेकिन सीमा { $limit } है।

# सुगम्य निर्गम के अर्थपूर्ण उपसर्ग।
semantic.prefix.error = त्रुटि:
semantic.prefix.warning = चेतावनी:
semantic.prefix.success = सफल:
semantic.prefix.info = सूचना:
semantic.prefix.timing = समय:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# अनुवादकों के लिए बहुवचन रूपों के उदाहरण।
# हिंदी में CLDR की दो श्रेणियाँ हैं: `one` (0 और 1 दोनों) तथा `other`।
# शून्य के लिए स्पष्ट `[0]` रूप CLDR की `one` श्रेणी से पहले चुना जाता है,
# ताकि "0 फ़ाइल" के बजाय स्वाभाविक वाक्य दिखे।
example.files_processed = { $count ->
    [0] कोई फ़ाइल संसाधित नहीं हुई।
    [one] { $count } फ़ाइल संसाधित हुई।
   *[other] { $count } फ़ाइलें संसाधित हुईं।
}

example.errors_found = { $count ->
    [0] कोई त्रुटि नहीं मिली।
    [one] { $count } त्रुटि मिली।
   *[other] { $count } त्रुटियाँ मिलीं।
}
manifest.budget.exceeded = { $stage } के दौरान { $limit } तक पहुँचने के बाद मैनिफ़ेस्ट का संसाधन बजट समाप्त हो गया।

cli.flag.env_allow_var.help = मैनिफ़ेस्ट env() सहायक के लिए अनुमत परिवेश चर।
cli.flag.env_block_var.help = मैनिफ़ेस्ट env() सहायक के लिए अवरुद्ध परिवेश चर।

# मैनिफ़ेस्ट जाँच (`netsuke check`).
cli.subcommand.check.about = बिल्ड बनाए या चलाए बिना मैनिफ़ेस्ट की जाँच करें।
cli.subcommand.check.long_about = चुने हुए मैनिफ़ेस्ट में ऐसी संरचनाएँ खोजें जो पार्स तो हो जाती हैं, पर सम्भवतः त्रुटिपूर्ण, असुरक्षित, अपोर्टेबल या कैशिंग के लिए हानिकारक हैं।
cli.subcommand.check.flag.rule.help = किसी नियम या श्रेणी की गंभीरता NAME=SEVERITY के रूप में निर्धारित करें।
cli.subcommand.check.flag.fail_on.help = वह गंभीरता जिस पर निष्कर्ष कमांड को विफल कर देते हैं।
cli.subcommand.check.flag.limit.help = रिपोर्ट किए जाने वाले निष्कर्षों की अधिकतम संख्या; 0 सभी को रिपोर्ट करता है।
cli.subcommand.check.flag.explain.help = मैनिफ़ेस्ट जाँचने के बजाय नियम-संदर्भ छापें।
check.threshold_exceeded = निष्कर्ष { $severity } सीमा तक पहुँच गए: रिपोर्ट किए गए { $reported } में से { $failing }।
check.threshold_exceeded.help = रिपोर्ट किए गए निष्कर्ष ठीक करें, --rule समायोजित करें, या --fail-on ढीला करें।
check.summary.counts = जाँच परिणाम — त्रुटियाँ: { $errors }, चेतावनियाँ: { $warnings }, सुझाव: { $advice }, दबाए गए: { $suppressed }।
check.summary.clean = कोई निष्कर्ष नहीं।
check.summary.truncated = { $shown ->
    [one] { $shown } निष्कर्ष दिखाया जा रहा है; --limit ने { $omitted } और छोड़ दिए।
   *[other] { $shown } निष्कर्ष दिखाए जा रहे हैं; --limit ने { $omitted } और छोड़ दिए।
}
check.rule.malformed = चयनकर्ता { $selector } NAME=SEVERITY के रूप में नहीं लिखा गया है।
check.rule.unknown = चयनकर्ता { $name } बताता है, जो न नियम है न श्रेणी।
check.rule.severity = चयनकर्ता { $name } गंभीरता { $severity } बताता है; { $values } में से एक अपेक्षित था।
check.fail_on.invalid = अज्ञात विफलता सीमा { $value }; { $values } में से एक अपेक्षित था।
check.source_index = पंक्ति { $line } पर निदान हेतु { $path } को अनुक्रमित नहीं किया जा सका: { $reason }।
status.tool.check = जाँच

# स्वचालित कॉन्फ़िगरेशन खोज के संदेश.
config.discovery.dangling_link = सांकेतिक लिंक का लक्ष्य अनुपस्थित है।
config.discovery.present_without_layer = प्रविष्टि मौजूद है पर उसने कोई कॉन्फ़िगरेशन परत नहीं दी।
config.discovery.inspection_failed = प्रविष्टि की जाँच नहीं हो सकी।

# विश्वसनीय शेल समाधान। चयनकर्ता टोकन लोअरकेस निदान पहचानकर्ता हैं; उनके आसपास का गद्य अनुवादित होता है, और प्लेसहोल्डर प्रोग्राम-प्रस्तुत अंश रखते हैं जिनके आंतरिक शब्द पहचानकर्ता रहते हैं।
shell_selection.unknown = शेल “{ $name }” न तो अंतर्निहित शेल है और न ही ऑपरेटर द्वारा घोषित शेल।
shell_selection.unsupported = अंतर्निहित शेल “{ $name }” इस होस्ट पर समर्थित नहीं है।
shell_selection.unavailable = { $cause ->
    [search_path_unset] विश्वसनीय PATH सेट नहीं है, इसलिए शेल “{ $name }” को हल नहीं किया जा सकता।
    [no_admissible] कोई भी PATH प्रविष्टि स्वीकार्य निरपेक्ष निर्देशिका नहीं है, इसलिए शेल “{ $name }” को हल नहीं किया जा सकता। छोड़ी गई PATH प्रविष्टियाँ: { $skipped }।
    [not_on_search_path] शेल “{ $name }” के लिए निष्पादन योग्य “{ $executable }” किसी भी स्वीकार्य PATH निर्देशिका में नहीं है। छोड़ी गई PATH प्रविष्टियाँ: { $skipped }। पहली अनुपयोगी प्रविष्टि: { $first_unusable }।
    [system_location_directory] शेल “{ $name }” के लिए विश्वसनीय Windows PowerShell स्थान इस होस्ट पर उपलब्ध नहीं है।
    [system_location_missing] शेल “{ $name }” के लिए विश्वसनीय Windows PowerShell निष्पादन योग्य { $expected } पर अनुपस्थित है।
    [system_location_not_regular] शेल “{ $name }” के लिए विश्वसनीय Windows PowerShell पथ नियमित फ़ाइल नहीं है: { $expected }।
    [system_location_inspection] शेल “{ $name }” के लिए विश्वसनीय Windows PowerShell पथ का निरीक्षण नहीं किया जा सका।
    [missing] शेल “{ $name }” के लिए निष्पादन योग्य “{ $executable }” मौजूद नहीं है।
    [unusable] शेल “{ $name }” के लिए निष्पादन योग्य “{ $executable }” निष्पादित नहीं किया जा सकता: { $reason }।
    [unsafe_name] शेल “{ $name }” के लिए निष्पादन योग्य “{ $executable }” सुरक्षित Windows फ़ाइल नाम नहीं है। छोड़ी गई PATH प्रविष्टियाँ: { $skipped }।
   *[inspection] शेल “{ $name }” के लिए निष्पादन योग्य का निरीक्षण विफल रहा। छोड़ी गई PATH प्रविष्टियाँ: { $skipped }।
}
shell_selection.misconfigured = { $fault ->
    [reserved] { $key } पर शेल परिभाषा “{ $name }” का नाम देती है, जो एक अंतर्निहित शेल है।
    [duplicate] { $key } पर शेल परिभाषा “{ $name }” का नाम देती है, जिसे पहले की परिभाषा पहले ही घोषित कर चुकी है।
   *[spelling] { $key } पर शेल परिभाषा “{ $name }” का नाम देती है, लेकिन इसका निष्पादन योग्य इस होस्ट पर मान्य वर्तनी नहीं है।
}
shell_selection.environment.value = { $fault ->
    [not_unicode] { $variable } का मान मान्य Unicode नहीं है।
    [nul] { $variable } के मान में NUL वर्ण है।
   *[empty] { $variable } का मान खाली है।
}
shell_selection.environment.entry = { $fault ->
    [blank] रिक्त स्थान और टैब हटाने के बाद { $variable } की प्रविष्टि { $index } खाली है।
   *[malformed] { $variable } की प्रविष्टि { $index } मान्य एक्सटेंशन नहीं है।
}
shell_selection.help.registry = इस होस्ट पर समर्थित कोई अंतर्निहित शेल चुनें ({ $builtins }), या [[shells]] कॉन्फ़िगरेशन कुंजी से एक घोषित करें।
shell_selection.help.install = शेल जिस प्रोग्राम का नाम देता है उसे इंस्टॉल करें, या [[shells]] कॉन्फ़िगरेशन कुंजी से परिभाषा को निरपेक्ष निष्पादन योग्य पर इंगित करें।
shell_selection.help.environment = { $variable } की प्रविष्टियाँ शून्य से क्रमांकित करके इस आदेश से सूचीबद्ध करें: { $command }
