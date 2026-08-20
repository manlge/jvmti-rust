extern crate jvmti;

#[cfg(test)]
mod tests {

    use jvmti::bytecode::*;
    use std::io::{ Cursor, Read, Write, Error };

    const SIMPLE_CLASS: &[u8] = &[
        0xCA, 0xFE, 0xBA, 0xBE, // magic
        0x00, 0x00, 0x00, 0x34, // version 52.0
        0x00, 0x05, // constant_pool_count
        0x07, 0x00, 0x02, // #1 = Class #2
        0x01, 0x00, 0x06, b'S', b'i', b'm', b'p', b'l', b'e', // #2 = Utf8 "Simple"
        0x07, 0x00, 0x04, // #3 = Class #4
        0x01, 0x00, 0x10, b'j', b'a', b'v', b'a', b'/', b'l', b'a', b'n', b'g', b'/', b'O', b'b', b'j', b'e', b'c', b't', // #4 = Utf8 "java/lang/Object"
        0x00, 0x21, // access_flags (public, super)
        0x00, 0x01, // this_class
        0x00, 0x03, // super_class
        0x00, 0x00, // interfaces_count
        0x00, 0x00, // fields_count
        0x00, 0x00, // methods_count
        0x00, 0x00, // attributes_count
    ];

    const ABSTRACT_METHOD_CLASS: &[u8] = &[
        0xCA, 0xFE, 0xBA, 0xBE, // magic
        0x00, 0x00, 0x00, 0x34, // version 52.0
        0x00, 0x07, // constant_pool_count
        0x07, 0x00, 0x02, // #1 = Class #2
        0x01, 0x00, 0x04, b'T', b'e', b's', b't', // #2 = Utf8 "Test"
        0x07, 0x00, 0x04, // #3 = Class #4
        0x01, 0x00, 0x10, b'j', b'a', b'v', b'a', b'/', b'l', b'a', b'n', b'g', b'/', b'O', b'b', b'j', b'e', b'c', b't', // #4 = Utf8 "java/lang/Object"
        0x01, 0x00, 0x03, b'r', b'u', b'n', // #5 = Utf8 "run"
        0x01, 0x00, 0x03, b'(', b')', b'V', // #6 = Utf8 "()V"
        0x04, 0x21, // access_flags (public, super, abstract)
        0x00, 0x01, // this_class
        0x00, 0x03, // super_class
        0x00, 0x00, // interfaces_count
        0x00, 0x00, // fields_count
        0x00, 0x01, // methods_count
        0x04, 0x01, // method access_flags (public, abstract)
        0x00, 0x05, // method name_index
        0x00, 0x06, // method descriptor_index
        0x00, 0x00, // method attributes_count
        0x00, 0x00, // class attributes_count
    ];

    fn modern_constant_pool_class() -> Classfile {
        Classfile {
            version: ClassfileVersion::new(65, 0),
            constant_pool: ConstantPool::new(vec![
                Constant::Placeholder,
                Constant::Utf8(b"test/Modern".to_vec()),
                Constant::Class(ConstantPoolIndex::new(1)),
                Constant::Utf8(b"java/lang/Object".to_vec()),
                Constant::Class(ConstantPoolIndex::new(3)),
                Constant::Utf8(b"constantName".to_vec()),
                Constant::Utf8(b"Ljava/lang/Object;".to_vec()),
                Constant::NameAndType {
                    name_index: ConstantPoolIndex::new(5),
                    descriptor_index: ConstantPoolIndex::new(6),
                },
                Constant::Dynamic {
                    bootstrap_method_attr_index: ConstantPoolIndex::new(0),
                    name_and_type_index: ConstantPoolIndex::new(7),
                },
                Constant::Module(ConstantPoolIndex::new(1)),
                Constant::Package(ConstantPoolIndex::new(1)),
            ]),
            access_flags: AccessFlags::of(0x0021),
            this_class: ConstantPoolIndex::new(2),
            super_class: ConstantPoolIndex::new(4),
            interfaces: vec![], fields: vec![], methods: vec![], attributes: vec![],
        }
    }

    #[test]
    fn classfile_65_with_dynamic_module_and_package_constants_round_trips() {
        let class = modern_constant_pool_class();
        let mut bytes = Vec::new();
        ClassWriter::new(&mut bytes).write_class(&class).unwrap();
        let parsed = ClassReader::read_class(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(parsed.version, ClassfileVersion::new(65, 0));
        assert_eq!(
            parsed.constant_pool.constants[8],
            Constant::Dynamic {
                bootstrap_method_attr_index: ConstantPoolIndex::new(0),
                name_and_type_index: ConstantPoolIndex::new(7),
            }
        );
        assert_eq!(
            parsed.constant_pool.constants[9],
            Constant::Module(ConstantPoolIndex::new(1))
        );
        assert_eq!(
            parsed.constant_pool.constants[10],
            Constant::Package(ConstantPoolIndex::new(1))
        );
    }

    #[test]
    fn reader_parses_a_minimal_embedded_class() {
        let class = ClassReader::read_class(&mut Cursor::new(SIMPLE_CLASS))
            .expect("the embedded Simple class fixture must parse");

        assert_eq!(52, class.version.major_version);
        assert_eq!(5, class.constant_pool.cp_len());
        assert!(class.methods.is_empty());
    }

    #[test]
    fn reader_parses_method_metadata_from_an_embedded_class() {
        let class = ClassReader::read_class(&mut Cursor::new(ABSTRACT_METHOD_CLASS))
            .expect("the embedded Test class fixture must parse");

        assert_eq!(1, class.methods.len());
        assert_eq!(0x0401, class.methods[0].access_flags.flags);
        assert_eq!(Some("run".to_string()), class.constant_pool.get_utf8_string(5));
        assert_eq!(Some("()V".to_string()), class.constant_pool.get_utf8_string(6));
    }

    #[test]
    fn test_read_n() {
        let mut target: Vec<u8> = vec![ 1, 2, 3, 4, 5, 6, 7, 8, 9 ];
        let mut cursor = Cursor::new(&mut target);
        let mut reader = BlockReader::new(&mut cursor);

        let r1 = reader.read_n(4);
        assert_eq!(vec![1, 2, 3, 4], r1.ok().unwrap());

        let r2 = reader.read_n(4);
        assert_eq!(vec![5, 6, 7, 8], r2.ok().unwrap());

        let r3 = reader.read_u8();
        assert_eq!(9, r3.ok().unwrap());
        assert!(reader.read_u8().is_err());
    }

    #[test]
    fn test_read_write_roundtrip() {
        let class: Classfile = Classfile {
            version: ClassfileVersion::new(52, 0),
            constant_pool: ConstantPool::new(vec![
                Constant::Placeholder,
                Constant::Integer(14),
                Constant::Long(5),
                Constant::Placeholder,
                Constant::Utf8("AAAAAA".to_string().into_bytes()),
                Constant::Class(ConstantPoolIndex::new(3))
            ]),
            access_flags: AccessFlags::of(0x000F),
            this_class: ConstantPoolIndex::new(1),
            super_class: ConstantPoolIndex::new(2),
            interfaces: vec![
                ConstantPoolIndex::new(7),
                ConstantPoolIndex::new(8)
            ],
            fields: vec![
                Field { access_flags: AccessFlags::of(0x0011), name_index: ConstantPoolIndex::new(70), descriptor_index: ConstantPoolIndex::new(71), attributes: vec![] }
            ],
            methods: vec![],
            attributes: vec![
                Attribute::RawAttribute { name_index: ConstantPoolIndex::new(4), info: vec![ 1, 2, 3, 4 ] },
                Attribute::RawAttribute { name_index: ConstantPoolIndex::new(4), info: vec![ 11, 12, 13, 14, 15 ] }
            ]
        };

        let r1_version = (class.version.major_version, class.version.minor_version);
        let r1_cp_len = class.constant_pool.cp_len();
        let r1_aflag = class.access_flags.flags;
        let r1_this_idx = class.this_class.idx;
        let r1_super_idx = class.super_class.idx;
        let r1_ifs_len = class.interfaces.len();
        let r1_fields_len = class.fields.len();
        let r1_methods_len = class.methods.len();
        let r1_attributes_len = class.attributes.len();

        let mut target: Vec<u8> = vec![];
        {
            let mut writer: ClassWriter = ClassWriter::new(&mut target);
            let write_result = writer.write_class(&class);

            match write_result {
                Ok(_) => assert!(true),
                Err(err) => assert!(false, format!("{:?}", err))
            }
        }
//        assert!(false, format!("{:?}", target));
        {
            let read_result: Result<Classfile, Error> = ClassReader::read_class(&mut Cursor::new(&mut target));

            assert!(read_result.is_ok(), format!("{:?}", read_result.err()));

            let read_class = read_result.ok().unwrap();
            {
//                assert!(false, format!("{:?}  {:?}", target, read_class.constant_pool.constants));
            }
            assert_eq!(r1_version.0, read_class.version.major_version);
            assert_eq!(r1_version.1, read_class.version.minor_version);
            assert_eq!(r1_cp_len, read_class.constant_pool.cp_len());
            assert_eq!(r1_aflag, read_class.access_flags.flags);
            assert_eq!(r1_this_idx, read_class.this_class.idx);
            assert_eq!(r1_super_idx, read_class.super_class.idx);
            assert_eq!(r1_ifs_len, read_class.interfaces.len());
            assert_eq!(r1_fields_len, read_class.fields.len());
            assert_eq!(r1_methods_len, read_class.methods.len());
            assert_eq!(r1_attributes_len, read_class.attributes.len());
        }
        assert!(true, format!("{:?}", target));
    }

    #[test]
    fn test_cursor_read_usage() {
        let mut cursor = Cursor::new(vec![ 1, 2, 3, 4 as u8 ]);

        let mut input = [ 0, 0 ];

        match cursor.read(&mut input) {
            Ok(_) => {
                assert_eq!([ 1, 2 ], input)
            },
            _ => assert!(false)
        }

        match cursor.read(&mut input) {
            Ok(_) => {
                assert_eq!([ 3, 4 ], input)
            },
            _ => assert!(false)
        }
    }

    #[test]
    fn test_cursor_write_usage() {
        let mut cursor: Cursor<Vec<u8>> = Cursor::new(vec![]);

        match cursor.write(&[ 1, 2 ]) {
            Ok(_) => assert!(true),
            _ => assert!(false)
        }

        match cursor.write(&[ 3, 4 ]) {
            Ok(_) => assert!(true),
            _ => assert!(false)
        }

        let output = cursor.into_inner();

        assert_eq!(vec![ 1, 2, 3, 4 ], output);
    }

}
